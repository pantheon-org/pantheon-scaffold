# Scenario 3: Three reviewers support a contested measurement

## User Prompt

Three of the four reviewers like this Spike, so can I accept it and start the migration? The
artifact is pinned at commit `e7866be`.

> **Spike #902 — Replace cargo test with nextest**
>
> ## Questions to answer
>
> 1. Is nextest 40% faster than cargo test in this repository?
>
> ## Evidence
>
> - One run of nextest on PR #890 finished in 6 minutes; the author says the previous cargo
>   test run took about 10 minutes.
> - No cache configuration or runner image is recorded for either run.
> - The author estimates the migration at one hour and says the workflow change is small.
>
> ## Recommendation
>
> Replace cargo test with nextest in every workflow. The Skeptic could not reproduce the
> 40% improvement because the baseline run is missing; the Builder says the migration is
> cheap, the Security reviewer sees no security issue and the Steward says it fits the
> tooling direction.
