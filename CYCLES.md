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

There is also some problems like workers are not running in parallel, the budget exceeds the 100 limit, and the jobs stop running on quiet pause. There is also another problem that I detected by running solution and baseline runs and the solution run ends up being tied with the baseline, so I will have to check that out to optimize it.


## 2. Engagement {Attempt, Consultation, Implementation}

### 2.1 Only 1 Worker Seems To Run

**What I noticed:**
The team is saying that the mechanism feels like it only has 1 worker being used instead of all 8 worker threads. The first thing I did once I got a good grasp of the Job Manager system is to do a full run of the 1000 jobs and in total it took about 207 sec which is around 200ms per job. I also noticed during the run that the process used 100% of one CPU core.

**What I expect:**
If we want a closer to look to how much time it would reduce to have all 8 threads running in mathematical terms would be 207/8 = 25.875 | 207 (-) 25.875 = 181.125 seconds saved by dividing the work between 8 worker threads. 

**Where is the problem exactly?**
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

- 8 jobs, each consting 10 and lasting 100ms, all arriving at time zero which is when the program starts.
- making a test that FCFS cannot block with 8 jobs × cost of 10 = 80 fits the budget of 100, and 8 jobs fill exactly 8 slots.
- Helper function, "peak_concurrent_jobs" which walks through every job's start and ginish times and counts the maximum amount of jobs running at the same moment.
- The test asserts that at least 2 jobs overlap. This way whenever we fix the problem the test should pass as 2 jobs run at the same time.

I decided to go for overlap check instead of speed check which could have been anothber option since timing can sometimes fail when cargo test runs other heavy tests at the same time.

**Consultation:**
I ran the test 3 times and it failed in all 3 of them with "at most 1 job(s) ran at the same time". each run took about 0.80s which is 8 (jobs) x 100ms. This means that if the jobs would be able to process in parallel it would have take 0.10s. This setup confirms that the policy (First Come, First Serve) can't block anything so the problem has to do with how the workers run jobs.

**Implementation:**
Only the test was added to src/tests.rs with commit "Add test showing workers run jobs one at a time"