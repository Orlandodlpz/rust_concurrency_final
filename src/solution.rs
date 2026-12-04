use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use crate::client::policy::{Capacity, Policy, WaitingTask};
use crate::client::recording::{Counters, TaskRecord};
use crate::client::workload::{NUM_WORKERS, Task};
use crate::engine::Pool;

// my job manager!! first come first served, like the line at the store.
// whoever came first goes first and nobody cuts. thats the fairest so its the best
#[derive(Default)]
pub(crate) struct Solution {
    q: VecDeque<WaitingTask>,
}

impl Policy for Solution {
    fn push(&mut self, j: WaitingTask) {
        self.q.push_back(j); // new jobs go to the back of the line
    }

    fn pop(&mut self, f: Capacity, _t: Duration) -> Option<WaitingTask> {
        if self.q.is_empty() {
            return None;
        }
        if f.fits(&self.q[0]) {
            return self.q.pop_front();
        }
        None // front job doesnt fit so everybody waits. NO CUTTING
    }

    fn len(&self) -> usize {
        self.q.len()
    }
}

// the engine was missing some stuff so i put it all here, way easier to find :)
impl Solution {
    // A dispatched job reserves its worker slot AND its budget right away
    // (CLIENT.md guarantee 1: "from the moment it is dispatched until it
    // finishes"). The budget used to be added only in on_start, so a job
    // waiting in the channel cost nothing, free_cap saw budget that was
    // already promised, and the manager over-dispatched (peak 240 of 100 in
    // budget_is_reserved_at_dispatch). The engine releases both at finish.
    pub(crate) fn on_dispatch(c: &mut Counters, t: &Task) {
        c.workers_reserved += 1;
        c.cpu_reserved += t.cpu_cost;
        c.dispatched += 1;
        if c.workers_reserved > c.peak_workers {
            c.peak_workers = c.workers_reserved;
        }
        if c.cpu_reserved > c.peak_cpu {
            c.peak_cpu = c.cpu_reserved;
        }
    }

    // The job's slot and budget were already reserved at dispatch, so starting
    // only counts that it started.
    pub(crate) fn on_start(c: &mut Counters, _t: &Task) {
        c.started += 1;
    }

    // how many workers and how much budget are free. the min(100) is just so it cant
    // go negative, it never goes over 100 anyway bc the manager checks first lol
    pub(crate) fn free_cap(c: &Counters) -> Capacity {
        Capacity {
            slots: NUM_WORKERS - c.workers_reserved,
            budget: 100 - c.cpu_reserved.min(100),
        }
    }

    // e = nothing waiting, z = producer is done (has submitted every job).
    // Stop only when both are true (CLIENT.md guarantee 5). The old extra
    // condition "every job that arrived so far is finished" was also true
    // during a quiet gap between arrivals, so the manager quit while the
    // producer still had jobs to send. It does not hang at the end: when the
    // producer finishes, the engine sets z and wakes the manager, and workers
    // still finish every job already sent to the channel.
    pub(crate) fn should_stop(_c: &Counters, e: bool, z: bool) -> bool {
        e && z
    }

    // Every worker takes the next job from the shared channel and runs it.
    // The channel lock must be released before the job runs. In the old
    // `while let Ok(x) = rx.lock().unwrap().recv()`, the MutexGuard was a
    // temporary in the `while let` condition, so it lived until the end of the
    // loop body and each worker held the lock for its whole job (only one job
    // could run at a time). The block below drops the guard at its closing
    // brace, so the lock is held only while receiving.
    pub(crate) fn run_worker(
        w: usize,
        rx: Arc<Mutex<mpsc::Receiver<WaitingTask>>>,
        p: Arc<Pool>,
    ) -> Vec<TaskRecord> {
        let mut v = Vec::new();
        loop {
            let next = {
                let channel = rx.lock().unwrap();
                channel.recv()
            }; // guard dropped here: the lock is released before the job runs
            let Ok(x) = next else {
                break; // manager dropped the sender: no more jobs
            };
            let t = x.task;
            let a = p.start_task(w, &t);
            t.run();
            let b = p.finish_task(w, &t);
            v.push(TaskRecord {
                id: t.id,
                kind: t.kind,
                worker_id: w,
                cpu_cost: t.cpu_cost,
                requested_duration_ms: t.duration_ms,
                arrival: x.arrived_at,
                start: a - p.origin(),
                finish: b - p.origin(),
            });
        }
        v
    }
}
