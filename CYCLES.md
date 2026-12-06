# CSCI 3334-01 - Final: Cycles

A *Cycle* is defined as the 5 steps that it takes to complete and review a project in this case:
1. Perplexity(0)
2. Comprehension(1)
3. Engagement(2)
4. Discourse(3)
5. Reflections(4)

#### This document includes all the 5 steps of the Cycle + the subcycles in step 2 while trying to solve the problems.

## 0. Perplexity: My first reaction to the assignment.
When I opened the assignment and looked through the README and CLIENT.md files, I noticed that there is some problems to how the Job Manager behaves, how workers run jobs, where and how the budget for the jobs is allocated and jobs stopping after a quiet pause, etc. 

I can also notice that there are some differences on design between the client and the developer that worked on this Job Manager before. The developer had design this Job Manager as a FIFO queue which could perhaps be related to the problems that are occurring.

How does each problem relates to how threads and workers are being managed? I do not know, but I want to see how the workers and threads work and how I can make it more efficient.

## 1. Comprehension: Understanding the Problem
From my understanding I am a Senior Dev that is going to take over a project and this is a Job Manager. The system of the Job Manager flows in the following way: There is a Producer who submits/push a job to the dispatch policy, then the Manager asks the policy for a job that fits the capacity. Then the Manager takes that job and sends it to the Channel where the job goes to the workers. There is also a Monitor that samples the counters every 100ms.

The current iteration is the one made by the Junior Dev. This is a FIFO queue where like a line in a store, push a new job and pop sends the job to the workers if the job fits, if not the system waits.

This is the limits and guarantees of the task manager:
- Jobs: 1000
- Workers: 8
- Budget: 100 units
- Manager keeps running at quiet periods. It stops when every job has been submitted and non is waiting.
- Workers run jobs in parallel. One worker-one job
- Jobs are dispatched exactly once.
- Reserved slots <= 8

some identified problems are: workers are not running in parallel, the budget exceeds the 100 limit, and the jobs stop running on quiet pause. There is also another problem that I detected by running solution and baseline runs and the solution run ends up being tied with the baseline, so I will have to check that out to optimize it.


## 2. Engagement {Attempt, Consultation, Implementation}

### 2.1 Only 1 Worker Seems To Run

The team is saying that the mechanism feels like it only has 1 worker being used instead of all 8 worker threads. The first thing I did once I got a good grasp of the Job Manager system is to do a full run of the 1000 jobs and in total it took about 207 sec which is around 200ms per job. I also noticed during the run that the process used 100% of one CPU core.

If we want a closer to look to how much time it would reduce to have all 8 threads running in mathematical terms would be 207/8 = 25.875 | 207 (-) 25.875 = 181.125 seconds saved by dividing the work between 8 worker threads. 

I think that the problem is located in the the jobs not being distributed to the other threads (Hypothesis 1). There must be something that is stopping the jobs being distributed. it probably has something to do with the "first come, first served" model that the Junior Dev worked on. If its not that then maybe the threads were not created (Hypothesis 2) and the job manager did not had a direction to go to more than the 1 standard thread.

#### 2.1.1 Analyze the starting CSVs
**Attempt:**

As the first experiment to discover more about the problem I went back to the starting CSV to look at how many "worker_id"s appear during the timing csv sheet to be able to know how much workers are being utilized right now

**Consultation:**

| Run | Workers that ran jobs | Most jobs running at once | Slots reserved (max) | Dispatched but not started (max) | Total job time | Makespan |
| --- | --- | --- | --- | --- | --- | --- |
| Baseline | 3 of 8 | 1 | 8 | 7 | 206.876 s | 206.884 s |
| Solution | 2 of 8 | 1 | 8 | 7 | 206.910 s | 206.920 s |

I noticed that the Baseline and Solution runs that I had made had from 2-3 workers during their Job Management. This completely ruled out my Hypothesis 2 which was that the threads were not being created. It as well rejected my first hypothesis of the problem coming from the first come first serve method from the Junior Dev. As we can see in the table both runs have 7 dispatched but not started jobs. With this we get to know that the problem is oriented to a "Why are the jobs being ran one at a time and not in parallel?"

**Implementation:**

*There was no implementation only analysis*

#### 2.1.2 Failing Test
The objective has changed from trying to identify if threads were being created to proving that the workers run jobs one at a time.

**Attempt:**

I tried to do a test that would prove that workers run jobs one at a time. "workers_run_jobs_in_parallel" in src/tests.rs. The tests consisted of:

- 8 jobs, each costing 10 and lasting 100ms, all arriving at time zero which is when the program starts.
- making a test that FCFS cannot block with 8 jobs × cost of 10 = 80 fits the budget of 100, and 8 jobs fill exactly 8 slots.
- Helper function, "peak_concurrent_jobs" which walks through every job's start and ginish times and counts the maximum amount of jobs running at the same moment.
- The test asserts that at least 2 jobs overlap. This way whenever we fix the problem the test should pass as 2 jobs run at the same time.

I decided to go for overlap check instead of speed check since timing can sometimes fail when cargo test runs other heavy tests at the same time.

**Consultation:**

I ran the test 3 times and it failed in all 3 of them with "at most 1 job(s) ran at the same time". each run took about 0.80s which is 8 (jobs) x 100ms. This means that if the jobs would be able to process in parallel it would have take 0.10s. This setup confirms that the policy (First Come, First Serve) can't block anything so the problem has to do with how the workers take turns to run jobs.

**Implementation:**

Only the test was added to src/tests.rs to check for amount of jobs ran one at a time. commit 4b1b062
#### 2.1.3 Why The Workers Take Turns
With "Failing Test" now I know that the problem has to be related to how workers process jobs. 

**Attempt:** 

Threads/workers typically use locks to organize between jobs. I looked at solution.rs and the lock on the workers was inside the while let condition where we put the params. I would expect the lock to be held for the first pass of the loop (first job). It could also be about the way that workers get jobs and work at them.

**Consultation:**

To check my solution.rs lines Claude wrote a standalone Rust program to figure out if the lock is free while the loop body runs and jobs are processed. 

The little program that Claude made to check the lock is the following:

```
// solution.rs script with .lock inside condition
while let Ok(job) = rx.lock().unwrap().recv() {
    let free = rx.try_lock().is_ok(); // is the lock free while the job runs?
    println!("job {job}: lock free? {free}");
}

// a script with the lock in its own statement
loop {
    let next = rx2.lock().unwrap().recv(); // guard dropped at the end of this statement
    let Ok(job) = next else { break };
    let free = rx2.try_lock().is_ok();
    println!("job {job}: lock free? {free}");
}
```

The results that I got were that: the lock pertaining to the original solution/lines was still locked when a job was running which is restricting other jobs to process with other workers. In the code that has the .lock() in its own statement inside the loop; the lock was free whenever jobs were running. tried it with 2 different jobs. 

- `Solution.rs` original lock in the condition:
    - Job 1: The lock was free? false
    - Job 2: The lock was free? false
- lock in its own statement first:
    - Job 1: The lock was free? true
    - Job 2: The lock was free? true

This little program proved that the lock is still being held while the job runs when running the original code portion in `solution.rs`. This proved that my original theory of the lock being held until the 1st iteration is wrong. 

What is the cause of this? A `MutexGuard` that is returned when the lock() function is called. This guard holds the lock and every other thread/workers from calling their own lock by making them wait until the lock in the first call is free. When a guard is dropped the lock is automatically released, this happens in every iteration of the lock() call when it is in its own statement. 

Apparently this type of situation: tying a resource (lock) to a value's lifetime (MutexGuard) is called RAII which stands for "Resource Acquisition Is Initialization".

Now to why this problem happens in solution.rs. This is because the guard on (previous) line 83 is a temporary value; the guard is never stored in a variable and Rust deliberately drops temp values when the loop gets to the end of the temp scope which is what happens during the solution.rs loop -->

```
while let Ok(x) = rx.lock().unwrap().recv() {
            let t = x.task;
            let a = p.start_task(w, &t);
            t.run();
            let b = p.finish_task(w, &t);
            ...
        }
```
During the `while let` condition, the temp scope is the body of the loop and Rust treats the while let condition as a loop wrapping a `match` and a match only keeps the condition's temp values until the match finishes keeping the lock "locked".

So the worker basically held the key for the entire job while the other 7 were waiting for their turn to take on a job.

*What is a `match`? A match checks a value against a list of patterns and runs the code for the first pattern that fits.*

**Implementation:**

The plan to implement this fix is to repalce while let with a normal loop that receives the job from inside the code block this way the `MutexGuard` is stored in a variable inside the code block and it is dropped at the end of the block. Simple terms: the lock is released before a job runs so other workers can take jobs.

I will after re-run the test `workers_run_jobs_in_parallel` 3 times to verify that each worker is working as intended, do a full run, and a full suite run to check for any new problems that may have arise from solving this one.

What were the results? 
- the test `workers_run_jobs_in_parallel` passed all 3 out of 3 tests with 100ms per 8-job cycle (was 800ms and failed all tests), that's 8 jobs getting done in 1.
- All 8 workers ran between 114-132 jobs each, 8 jobs running at the same time (1:1 | worker:job) and CPU performance at 581% (it was 100%)
- Full run metrics: 207s of full run were reduced to 33.87s on one run each in my MacBook which is like a 8 second difference from my guess in section 2.1 of the doc. 
- Full suite metrics: the same 7 client tests still failed so nothing new broke

In conclusion, we can confirm that the `MutexGuard` temp scope is what forced jobs to run one at a time.

### 2.2 Budget Goes Over 100 Units

When reading the README.md some of the people in the team raised up another error that "the budget goes over 100 when lots of jobs show up"

After this, I went to the CLIENT.md to understand the client's guarantees. One of them says that "A dispatched job reserves one worker slot and its cost from the moment it is dispatched until it finishes". 

When I was finishing Subcycle 2.1 the full run reported that the peak budget achieved was 205/100 which is wayyyy over the 100 unit budget that the client guaranteed. The baseline comparison also started failing on `peak_cpu <= CPU_BUDGET`. I would say that the problem is in how the budget is allocated into the workers. In the README.md it says that the budget is added when a worker start running a job, but it never says anything about until when the budget is allocated for those jobs, so the system is probably overloading itself since there isn't any point when the budget allocation stops.

*Update*: Found that when a job finishes engine.rs:116 runs `cpu_reserved -= t.cpu_cost` which releases the cost per job from the budget.

**Attempt**

The answer to the problem ended up being in the flow of the manager-worker and when budget is being counted. 

In solution.rs line 41 to 56, `on_dispatch` reserves the worker slot, but the budget is not counted until the worker gets the job. Which means that the manager just keep sending jobs because it thinks that the budget is free. 

To ensure this is what is causing the trouble I will create a test that will send the workers 8 jobs at the same time, with each costing 30/100 units from the budget. this way we test specifically that budget does not go over 100. This should decide when the fix is implemented and when it is still wrong. I expect it to peak up to 240 = 8 jobs x 30 units. 

**Consultation**

The test `budget_is_reserved_at_dispatch` was written in tests.rs. The test failed 3/3 times with the peak budget reaching to 240 on all 3 which aligns with my expectation, this means that the manager sends all 8 jobs because `free_cap` saw the full 100 units available.

The test confirmed that the budget is not being counted until on_start which is too late since the job is already sent.

**Implementation**

The plan to fix the problem is to move the budget reservation from function `on_start` (process where worker starts a job) to `on_dispatch` (process where manager sends jobs to workers), that way the cost of each job is counted before the worker receives the job which aligns with guarantee 1 of CLIENT.md "*A dispatched job reserves one worker slot and its cost from the moment it is dispatched until it finishes.*". 

For validation and confidence in the result I would re-run `budget_is_reserved_at_dispatch` three times, a full run, a full suite and the baseline comparison again.

The results I got were the following:
- The test passed 3/3 in 0.30s 3 batches of 100ms, so we can confirm that the problem is fixed and budget never exceeds 100.
- In the full suite client failures went from 7 to 3
- The full run results were as expected with 100/100 peak budget in 42.34s. So overall time of a single run went from 33s (over budget) to 42s.
- I ran 4 baseline comparisons. Three of them passed with a runtimes of 38s - 41s for both baseline and solution runs and results were tied on each test.

In conclusion, we moved the counting of the jobs from start to dispatch which fixed the overbudget problem. You may have also noticed that I mentioned that 3 of 4 baseline comparisons passed. The failed one is related to the following problem.

### 2.3 Jobs Stop After A Quiet Pause

In README.md one of the team members mentioned that they felt that jobs would stop running if there is a quiet pause. The Junior Dev responded that he made the Job Manager to quit fast as soon as everything that arrived is done and the queue is empty because jobs kept coming nonstop anyway. 

In CLIENT.md, the client states as one of its guarantees that "The manager keeps running through quiet periods. It stops only after the producer has submitted every job and no job is waiting."

What I notice first based on this information is that something happens in the process where a producer submits a job. Its probably something along the lines that the jobs get stuck in that process while everything else just quits since the README.md mentions that it only takes into account when everything arrived is done and the queue is empty, but what about that remaining processes.

Besides this in our experiments during problem 2.2 there was information on the data that backed up this complaint by the team members.
- The 1st run of the baseline comparison stopped after 1 of 1000 jobs.
- The remaining 3 client tests failing are all about gaps between arrivals which could also signal what is wrong with the jobs not being ran if there is a quiet pause.

**Attempt:**

I am gonna try to prove that the manager quits during a gap between arrivals even if the producer hasn't submitted every job. This is because I looked that the jobs aren't stuck in the producer, but they just have not gotten there because the producer sends them with random gaps.

I found in solution.rs line 75 to 78 that we can see that the variable `d` is true during a gap so the manager stops. This differs from what is mentioned in the Client's guarantee -> allows stopping when the producer has submitted everything and nothing is waiting.

The way to prove that the manager quits during a gap between arrivals is to make a test `manager_keeps_running_through_quiet_pause` that sends 3 jobs 200ms apart so that each job finishes before the next one arrives. It tests that all 3 can be completed.

I am expecting that only 1 of these 3 jobs completes. The 200ms gap makes this possible since the gap is long enough. After the fix I would expect that all 3 complete and the test is passed.

**Consultation:**

I ran the test 3 times, it failed 3 out of the 3 times it was ran and on all 3 only completed 1 of 3 jobs. One interesting metric though was `time`. all three runs finished in 20ms which is right after finishing the first job, very far from the 200ms gap added in-between jobs. Different from the 1st baseline comparison this one fails everytime because of the 200ms gap guaranteeing that job 1 finishes first.

Why does this happen? this is because after job 1, the queue gets completely freed up and every job that had arrived is done so in solution.rs `e` (queue empty) && `d` (every job that arrived so far is done) variables were true and it led to the manager to quit even if the producer still had 2 other jobs to send.

**Implementation:**

The plan is to remove variable `d` from the should_stop function, the manager then only stops when `e` && `z` are "True". This way it stops only when nothing is waiting and the producer has submitted every single job. This solution is one of the client's 5 guarantees. Before, `d` was true so every quiet gap would cause the manager to quit early.

One of the Junior Dev's worry  is that without `d` the manager would hang forever at the end, but in all reality it does not causes that because when the producer finishes, the system sets `z` to true and it wakes the manager so it stops. Another option is to do `e` && `z` && `d` but it would only add up more time.

Like in previous problems, once I implement the change I will re run the test `manager_keeps_running_through_quiet_pause`, run a full suite of all client tests which should pass the last 3 failing tests, a full run and the baseline comparison three times.

After implementing the changes the results that I got were:

- The test passed 3 out of 3 times in 0.43s/430ms, which is about 2 gaps and the job completions. Since the 1st job does not have a gap at the start.
- For the full suite all 20 tests (17 client tests and three Claude added) passed and 0 failed.
- In the full run all 1000 jobs took 40.74s, with a peak budget of 100/100.
- In the baseline comparisons all 3 passed, but the baseline and solution runs are still tied in time.

In conclusion, I took variable `d` out which was causing the early manager stoppage. All 3 main problems presented in the README.md have been completed and the manager fits exactly the client's guarantees. The solution and baseline metrics are still tied since I have not focused on improving the time to complete the jobs.

### 2.4 Improving The Solution

Now that I have addressed all of the team concerns, the most important thing remains which is what I was asked to do in the first place. To improve the time that it takes for 1000 jobs to run.

As of now, even with all the fixes the Baseline and Solution policies are tied because the FIFO policy from the Junior Dev works the same way as the baseline. 

Some things to take into account is that the client allows jobs to be stored in any data structure and return them in any order, the only requirement is that pop has to return a job that fits the budget and worker slot.

There is also the WAIT lines I got in the 2.2 comparison output: "Manager: WAIT | 259 waiting, 3 free slots, 25 free budget", and the workload table in CLIENT.md that shows that `Io` jobs (about 70% of the total = 700 jobs) cost 10 and `Cpu` jobs (about 300 jobs) cost 35.

I think that the fix is gonna be a policy to keep workers and budget busy. If `Io` jobs cost 10 and there is 700 of them I am pretty sure there is a way to organize them so that the budget counting is optimized and the solution policy is faster than the baseline. Time is probably being lost in how the FIFO queue is managing budgets and job structuring.

**Attempt:**

I am gonna replace the junior dev's FIFO queue into 2 separate queues, one for `Cpu` jobs and one for `Io` jobs. Putting as a priority `Cpu` jobs, `pop` will return a `Cpu` that fits, if it doesn't fit it returns an `Io` job that fits the budget. Otherwise it just waits for budget to free up. Why prioritize `Cpu` jobs? this way it keeps `Cpu` jobs from piling up at the end of the run where only 2 `Cpu` jobs can run at the same time due to budget.

Pretty straightforward and related to how my guess that time was lost in how jobs were getting managed. In the FIFO queue implemented by the Junior Dev, the `Cpu` jobs are blocking the cheap `Io` jobs from running because the queue is just waiting until more budget is available to fit the `Cpu` job next in queue without taking into account that it may have 20 of budget available and 2 worker slots free that could take 2 `Io` jobs.

Packing is also one of the things that I want to do. Basically packing the jobs so that I get to use the whole budget as much as possible an example is like putting 2 `Cpu` + 3 `Io` which equals exactly 100 of cost, which optimizes the process to complete jobs more efficiently. 

The problem is in solution.rs lines 12 to 35. This is the solution policy which is what we give to the client. the `Solution` struct and its `push`, `pop` and `len` calls.

I'll prove the hypothesis by writing another unit test `policy_skips_blocked_cpu_job_for_io_that_fits` that will push a `Cpu` job (cost = 35), then an `Io` job (cost = 10) and it calls `pop` with 3 free slots and 25 free budget so that `Io` jobs can take over.

At the end, I will run the 3 Baseline comparisons to see if anything changed in the time.

I expect the test to fail with the current FIFO queue and then pass after the change, then Solution to beat the Baseline metrics by a few percent, all 21 tests passing and peak budget up to 100.

**Consultation:**

After running the test, all 3 runs failed terminating at 0.00s with a `None` policy returned. The policy returning `None` means that the FIFO policy chose to wait, even if it had 25 budget and 3 worker slots free and an `Io` job was already in the queue. So the policy deliberately chose to wait until there was enough budget for the `Cpu` job. This confirms my hypothesis that the policy was managing jobs and budgets in a not efficient way.

**Implementation:**

Right now, Baseline and Solution comparisons runs are tied (loss/win % per run: +0.01%, +0%, -0.13%). With the queue changes pop returns the oldest dated `Cpu` job if it fits, if it doesn't then `Io` will follow, if not either then it just waits for budget to free up.

After implementing the change I will re run the unit test 3 times, the full suite, one full run and the Baseline comparison 3 times.

The results I got after adding the change were:

- The unit tests passed 3 out of 3 times compared to the 3/3 failed from before.
- In the full suite all 21 tests passed
- The full run took 40s with peak budget 100/100 and the mean wait time dropped from 10s to 5.4s
- In the Baseline comparisons, Solution run 1 and 2 improved time by +7.49% and +7.20%, but the third one had a loss of -5.01%. 

Why did Baseline comparison run 3 failed in beating the Baseline policy? `Io` jobs kept refilling every small time gap in the policy so the second `Cpu` job was never able to fit and The last 6 jobs out of the 1000 were `Cpu` Jobs (35 cost). The last 6 seconds of the 3rd run ran at 70% budget, staying at 2 `Cpu` jobs at a time.

I saw already that the last change improved the time that jobs took to complete but on the last Baseline comp run I found that the Solution policy ran slower than the baseline.

The plan now is to make a change that while a `Cpu` job is waiting and fewer than 2 `Cpu` jobs are running, and an `Io` job only goes if it leaves free space for a 2nd `Cpu` job to be sent. Otherwise the policy will just wait until the a 2nd `Cpu` job can be sent (wait for budget to free up 35 and a worker slot). 

With this change I expect that waiting will not cause a stall in the run, because it never waits with nothing running (100 budget available).

I am doing a failing test `policy_holds_io_so_a_second_cpu_job_can_start` to be able to test whether the policy works correctly. The test is testing 1 `Cpu` + 5 `Io` jobs running with a `Cpu` and an `Io` is waiting. Once the change is done the test should expect the policy to wait until there is enough space for a 2nd `Cpu` job. 

Once the change is implemented, same as previous problems, I will re run both policy tests (failing & unit test), the full test suite, the full run and the 3 Baseline comparisons.

I implemented the change and ran the aforementioned items. The results that I got were:

- The failing test passed 3 out of 3 runs, when before it failed 3/3 because `Io` jobs were filling the gap between `Cpu` jobs.
- I had to update the policy test, the 1st policy test failed after this change, because the old numbers (3 worker slots, 25 budget) meant that 1 `Cpu` was running, this number changed to the new partition 8 worker slots (6 free) and 30 of budget. It now passes all three runs so we good. 
- The full suite (22 tests) passed
- The full run ended in 38.61s with a peak budget of 100, 96.5% budget use (btw run 3 from previous change/fix had 82.3%).
- For the Baseline comparisons, I got a mean of +6.76% of time saved in the Solution runs + no losses which compared to the last comparison I saved time on all three. Time metric of the 3rd run was less clean because my mac went to sleep during the run, but the results still showed that the Solution policy is better in time.

In conclusion, I was able to identify how to improve the time of our Solution policy runs and solve it with 2 changes. Change 1 was the removal of the FIFO queue to two queues one for `Cpu` jobs and one for `Io` jobs, but let `Cpu` jobs pile up at the end which caused the 3rd run of the Baseline comparison to end in a loss of time. Then, change 2 was holding `Io` jobs until enough budget was available so that a 2nd `Cpu` job can get in. Budget use also went from 88% to 95% which is a great improvement if we are trying to maximize our efficiency. 

## 3. Discourse
#### Group: Angela Padilla and Luis Cavazos Cardena

### 3.1 Feedback (Angela Padilla):

**My feedback:**

Angela's First Fit result was the first thing that caught my eye because the same exact thing happened to me. Her one comparison run came out -5.05% and one of my 3 runs with almost the same idea came out -5.01%. Why did that happen? When I opened the `task_timings.csv` from my slow run, the last jobs to finish were all `Cpu` jobs and the last few seconds were running at like 70% budget. `Io` jobs kept grabbing every 10 or 25 units that freed up, so a `Cpu` job almost never got the 35 it needed, and they all piled up at the end where only 2 can run at the same time. She actually mentioned in her doc that bigger jobs could end up waiting longer, and I'm pretty sure that's what happened. Something worth trying is running the comparison at least 3 times and checking if her slow runs end the same way. What fixed it for me was putting `Cpu` jobs first and holding an `Io` job when a `Cpu` job is waiting and fewer than 2 are running. After that I got +5.97% to +7.52% on all 3 runs, so no more losses.

For the 3 bugs we pretty much did the same fixes. She stored the `recv()` in its own `let` line so the lock drops at the semicolon, and I used a block, but it's the same idea. She also noticed that the `.min(100)` in `free_cap` only stops an underflow and doesn't actually keep the budget under 100, which I never wrote down in my doc. I liked that she was honest about her first guess on the lock being wrong and that she thought about scanning the whole queue costing runtime complexity O(n) while the manager holds the lock. One small thing, btw: the junior dev's old comments above `on_dispatch` ("budget is NOT counted here on purpose") and `run_worker` are still there, and now they say the opposite of what the code does.

**Angela's Feedback To Me:**

I liked how Orlando went very into depth in each cycle. In order to solve the first problem, he ran multiple tests and did different checks to get to the conclusion that the lock wasn’t released until after the job was finished by the first worker. We did not exactly do the same step to find the problem but we both had a similar solution and his solution to this problem works very well. After Orlando modified the code so that the lock is released as soon as a job is given to a worker, he tested it 3 times to make sure his code worked. Orlando’s conclusion for the second problem was that the problem was in the on_dispatch function and found that the budget reservation should be there instead of the on_start function. Similarly to my idea, he swapped the budget reservation and tested his solution 3 times to make sure that everything was working well. His conclusion for the third problem after creating more tests was that the manager was stopping the program because the logic in the should_stop function wasn’t correct. After changing the function so that the program stops only when the queue is empty and the producer is done submitting every job. After fixing the logic, Orlando tested his solution 3 times to verify that his solution was working properly. After fixing the three main problems, Orlando wanted to optimize the program by changing the way that bigger budget jobs blocked the queue, so that if there is a job blocking the queue while a job with a smaller budget is next, the manager can dispatch the next job instead of idling. This was the same idea that I had, and Orlando implemented it and tested it 3 times. He found that his solution was not optimal every time he tested it. Because of his testing, I realized that I should have also tested my solution multiple times, and I hadn’t realized this possibility. Orlando then found how to make his previous attempt better and was able to find a solution that passes all tests, and is also better than the baseline. Orlando’s documentation was very well done and was easy to understand. I really like that he tested his solutions multiple times. He helped me understand things that I missed in my own implementations.

### 3.2 Feedback (Luis Cavazos Cardena):

**My Feedback:**

Reading Luis's policy was cool because we ended up in almost the same place but got there in different ways. We both figure out how many `Cpu` jobs are running from the free budget and slots with the same formula, (used budget − 10 × used slots) / 25, and we both hold `Io` jobs so a waiting `Cpu` job can get in. The difference is that he figured out beforehand that plain First Fit would pile up `Cpu` jobs at the end, and I only found that out when one of my comparison runs lost to Baseline. His policy also goes a step further than mine. Mine always goes for 2 running `Cpu` jobs, but his switches between 1 and 2 depending on how much `Io` and `Cpu` time is waiting in the queue. So my question is, how much of his time saved actually comes from that switch? He got +10.06% and +9.28%, and I got +5.97% to +7.52% always going for 2, but those were different random workloads, so we can't really compare them. Something worth trying is running the comparison 3+ times with `two` always true and 3+ times with the switch, that way the switch is the only thing changing.

I also liked his small examples for the bugs, like three 35-unit jobs adding up to 105, and the quiet pause test where only 2 of 5 jobs ran. His randomized test that checks every job fits, keeps each kind in order and never gets stuck is something I didn't think about, and I'm gonna try it on my policy. One thing worth knowing about taking out the `.min(100)` in `free_cap`: if the budget ever went over, it would panic in debug, but `cargo run --release` doesn't check for overflow, so `100 - c.cpu_reserved` would wrap around to a huge free budget instead of failing. It can't happen right now because the engine checks `fits` before reserving, but if he wants it to fail loudly, an `assert!(c.cpu_reserved <= 100)` would work in both modes.

**Luis' Feedback To Me:**

Great job overall your project flows very well and I was able to pick up on effective insights and I liked how you tested each idea before fixing it: a guess, a failing test, the fix, then running everything 3 times. Your small lock program in 2.1.3 was a really clear way to show the bug, and I appreciated that you were honest when results got worse, like the slowdown to 42 s after the budget fix and the 5% loss in your first policy, and that you explained why. Finding the Cpu-only tail at the end and fixing it by holding room for a second Cpu job was a smart catch. A few things to fix however that I noticed. The budget-use numbers don't match (96.5% in your results, but 95% in the conclusion). Run 3 should be redone or find a way to get it to align better . A couple of sentences are unclear: "(previous) line 83" (name the function instead), and why e && z && d "would add more time". Say "tests I added" rather than "three Claude added", or state clearly that Claude helped. There are also a few typos ("ginish", "repalce", "would have take", "did had"), and the Discourse section is still empty.  One idea to go faster: your policy always aims for 2 Cpu jobs. When mostly IO jobs are waiting, that limits how many IO jobs can run, so switching between 1 and 2  CPU  jobs based on how much of each kind is waiting could push your +6.76% closer to +9%.

## 4. Reflection

I have been working on this project for almost a week now, since monday and the things I have learned along the way whether its problem-solving, good way to do tests, how to think more like a software engineer and search for answers in the correct way.

Looking back at my Perplexity step 0. Back then, I did not understand a lot about the assignment. Things like threads, workers, jobs and how everything worked were things that I knew about very little or I didn't at all. Now, I feel like I have a good knowledgeable level about the problems from the assignment, about figuring out how a system that I have never seen works, and about how Rust works internally.

I also liked trying to make a hypothesis on each problem on (before any fix/changes) how the problem and fix/change was gonna be from a first read. In problem 2.2 my hypothesis ended up being wrong, but then my hypothesis from subcycle 2.4 was right. I think that trying to figure out a problem on your own is the best thing to do at the start since you test your problem solving and technical knowledge even if you end up being wrong or right it teaches you something.

I was able to learn more Rust syntax as well as improve my knowledge on concurrency problems such as MutexGuard and RAII, temporary scopes in conditions and new ways to solve the problem.

The process I wanted to follow was first doing a test to test my hypothesis, then implementing a fix, re run all base runs and metrics (Baseline comp., full runs, full suite, etc.). One of the times it actually caught something that helped me to improve time on completing jobs, right after change 1 of 2.4 I ran baseline comparisons to test for time between Solution and Baseline policies and a run scored -5.01% which helped me determine and implement the 2nd change.

I think I also learned to not trust everything that there is in the documents and to investigate further into the problem or issue reported. One example is the README.md sentence that assured that the budget mathematically cannot ever pass 100.

One problem I found really confusing was the first one ("Only one worker seems to run"). I took the longest in this one because I continued getting stuck one step after another, because nothing that I was implementing was working. The solution ended up depending on one single line in solution.rs that was hiding 7 of the 8 workers.

Reflecting on my talk with my peers, Angela also got about -5% in her one run of the Baseline comparisons when trying to beat the baseline results, Luis also reached almost the same policy by reasoning instead of testing (which I did).

I did rely on Claude for the code part of this project to help me write code and tests to prove my different hypotheses.

I think that if I had more time to look at the assignment I would keep trying to look at how to optimize the job completion and sending processes.

Overall, I like the project, I am not lying when I say that it took me a whole week. It was really challenging to figure stuff out but when I did I felt accomplished. I feel like this Final required me to finally employ my SWE process thinking and it also showed me many of the things that I was able to learn during the timeframe from Monday to Today.