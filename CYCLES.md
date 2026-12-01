# Cycles

A *Cycle* is defined as the 5 steps that it takes to complete and review a problem/stage:
1. Perplexity(0)
2. Comprehension(1)
3. Engagement(2)
4. Discourse(3)
5. Reflections(4)

#### This document includes all the 5 steps of the problems/stages that I saw most fit. Per each problem/stage in this document there is a **Cycle**.

## Stage 1: Only 1 Worker Seems To Be Running

### 0. Perplexity: 

#### What I noticed:

The team is saying that the mechanism feels like it only has 1 worker being used instead of all 8 worker threads. The first thing I did once I got a good grasp of the Job Manager system is to do a full run of the 1000 jobs and in total it took about 207 sec which is around 200ms per job. I also noticed during the run that the process used 100% of one CPU core.

#### What I expect:

If we want a closer to look to how much time it would reduce to have all 8 threads running in mathematical terms would be 207/8 = 25.875 | 207 (-) 25.875 = 181.125 seconds saved by dividing the work between 8 worker threads. 

#### Where is the problem exactly?
I think that the problem is located in the the jobs not being distributed to the other threads. There must be something that is stopping the jobs being distributed. it probably has something to do with the "first come, first served" model that the Junior Dev worked on. If its not that then maybe the threads were not created and the job manager did not had a direction to go to more than the 1 standard thread.

### 1. Comprehension {Attempt, Consultation, Implementation}

#### 1.1 Result Logs

| Run | Workers that ran jobs | Most jobs running at once | Slots reserved (max) | Dispatched but not started (max) | Total job time | Makespan |
| --- | --- | --- | --- | --- | --- | --- |
| Baseline | 3 of 8 | 1 | 8 | 7 | 206.876 s | 206.884 s |
| Solution | 2 of 8 | 1 | 8 | 7 | 206.910 s | 206.920 s |
#### Attempt:
As the first experiment to discover more about the problem I went back to the Stage 0 (full runs no fixes) CSV to look at how many "worker_id"s appear during the timing csv sheet. 
#### Consultation:
I noticed that the Baseline and Solution runs that I had made had from 2-3 workers during their Job Management. This completely ruled out my Hypothesis 2 which was that the threads were not being created. It as well rejected my first hypothesis of the problem coming from the first come first serve method from the Junior Dev. As we can see in the table both runs have 7 dispatched but not started jobs. With this we get to know that the problem is oriented to a "Why are the jobs being ran one at a time and not in parallel?"
#### Implementation:
*There was no implementation only analysis*

#### 1.2 Failing Test
The objective has changed from trying to identify if threads were being created to proving that the workers run jobs one at a time.

#### Attempt:

I tried to do a test that would prove that workers run jobs one at a time. "workers_run_jobs_in_parallel" in src/tests.rs. The tests consisted of:

- 8 jobs, each consting 10 and lasting 100ms, all arriving at time zero which is when the program starts.
- making a test that FCFS cannot block with 8 jobs × cost of 10 = 80 fits the budget of 100, and 8 jobs fill exactly 8 slots.
- Helper function, "peak_concurrent_jobs" which walks through every job's start and ginish times and counts the maximum amount of jobs running at the same moment.
- The test asserts that at least 2 jobs overlap. This way whenever we fix the problem the test should pass as 2 jobs run at the same time.

I decided to go for overlap check instead of speed check which could have been anothber option since timing can sometimes fail when cargo test runs other heavy tests at the same time.

#### Consultation:
I ran the test 3 times and it failed in all 3 of them with "at most 1 job(s) ran at the same time". each run took about 0.80s which is 8 (jobs) x 100ms. This means that if the jobs would be able to process in parallel it would have take 0.10s. This setup confirms that the policy (First Come, First Serve) can't block anything so the problem has to do with how the workers run jobs.

#### Implementation:
Only the test was added to src/tests.rs with commit "Add test showing workers run jobs one at a time"