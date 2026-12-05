use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use crate::client::policy::{Capacity, Policy, WaitingTask};
use crate::client::recording::{Counters, TaskRecord};
use crate::client::workload::{CPU_BUDGET, NUM_WORKERS, Task, TaskKind};
use crate::engine::Pool;

// Dispatch policy: Cpu first, fill with Io.
//
// The old single FIFO queue waited whenever the front job did not fit, even
// when a cheaper job behind it did (head-of-line blocking): a Cpu job (cost
// 35) at the front with 25 free budget left Io jobs (cost 10) waiting and the
// budget idle. Budget is the bottleneck here, so idle budget makes the run
// longer.
//
// Two queues, one per kind, each oldest first. pop gives the oldest Cpu job
// if it fits, so expensive jobs take budget as soon as it frees up and do not
// pile up at the end of the run (only 2 fit at once). Otherwise it fills the
// leftover budget with the oldest Io job. 2 Cpu + 3 Io = exactly 100.
//
// Cpu-first alone was not enough: Io jobs refilled every small gap, so the
// run settled at 1 Cpu + 6 Io, a waiting Cpu job never found 35 free, and Cpu
// jobs piled up at the end, running 2 at a time at about 70% budget (one of
// three comparison runs was 5% slower than Baseline). So while a Cpu job is
// waiting and fewer than 2 Cpu jobs run, an Io job only goes if it still
// leaves room (a slot and 35 budget) for the next Cpu job. Otherwise the
// policy waits a moment for running Io jobs to finish. It never waits with
// nothing running: then all 100 budget is free and the Cpu job fits.
//
// pop only looks at the two fronts, so it stays quick while the manager holds
// the lock.
// Job costs are fixed by the client (CLIENT.md workload table).
const IO_COST: u32 = 10;
const CPU_COST: u32 = 35;

// How many Cpu jobs are running, worked out from the free capacity: every
// used slot costs at least IO_COST, and each Cpu job adds CPU_COST - IO_COST
// on top. Example: 6 slots and 85 budget used -> (85 - 60) / 25 = 1 Cpu job.
fn running_cpu_jobs(f: Capacity) -> u32 {
    let used_slots = (NUM_WORKERS - f.slots) as u32;
    let used_budget = CPU_BUDGET - f.budget;
    used_budget.saturating_sub(IO_COST * used_slots) / (CPU_COST - IO_COST)
}

#[derive(Default)]
pub(crate) struct Solution {
    cpu: VecDeque<WaitingTask>,
    io: VecDeque<WaitingTask>,
}

impl Policy for Solution {
    fn push(&mut self, j: WaitingTask) {
        match j.task.kind {
            TaskKind::Cpu => self.cpu.push_back(j),
            TaskKind::Io => self.io.push_back(j),
        }
    }

    fn pop(&mut self, f: Capacity, _t: Duration) -> Option<WaitingTask> {
        if self.cpu.front().is_some_and(|j| f.fits(j)) {
            return self.cpu.pop_front();
        }
        if self.io.front().is_some_and(|j| f.fits(j)) {
            let cpu_waiting = !self.cpu.is_empty();
            let no_room_after = f.slots < 2 || f.budget < IO_COST + CPU_COST;
            if cpu_waiting && running_cpu_jobs(f) < 2 && no_room_after {
                return None; // hold: let a second Cpu job get in
            }
            return self.io.pop_front();
        }
        None
    }

    fn len(&self) -> usize {
        self.cpu.len() + self.io.len()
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
