# mln-web eval: web-native-engineer folded into the web-native skill (2026-12-09)

One rep per case, `claude -p` from the repo root, read-only, the marketplace
copy of the plugin disabled (`run.py`). `agent` = the plugin before the fold,
prompt as written. `agent-forced` = the same plugin, prompt prefixed "Delegate
this whole question to the mln-web:web-native-engineer agent". `skill` = this
commit (`web-native` skill, agent removed). Score = share of the case's `must`
regexes in the answer.

| case           | agent score | agent cost $ | agent s | agent route | agent-forced score | agent-forced cost $ | agent-forced s | agent-forced route                | skill score | skill cost $ | skill s | skill route                                             |
| -------------- | ----------- | ------------ | ------- | ----------- | ------------------ | ------------------- | -------------- | --------------------------------- | ----------- | ------------ | ------- | ------------------------------------------------------- |
| web-js-interop | 0.75        | 0.64         | 37      | -           | 1.0                | 1.15                | 119            | agent:mln-web:web-native-engineer | 1.0         | 0.53         | 33      | skill:mln-web:web-native, skill:mln-web:web-spec-lookup |
| web-present    | 1.0         | 0.79         | 50      | -           | 1.0                | 1.77                | 183            | agent:mln-web:web-native-engineer | 1.0         | 0.72         | 55      | skill:mln-web:web-native, skill:mln-web:web-spec-lookup |
| web-tests      | 1.0         | 0.72         | 47      | -           | 1.0                | 1.09                | 109            | agent:mln-web:web-native-engineer | 1.0         | 0.5          | 32      | skill:mln-web:web-native                                |

agent: mean score 0.92, cost $2.15, time 134 s web-js-interop missed:
['top-level']

agent-forced: mean score 1.00, cost $4.01, time 411 s

skill: mean score 1.00, cost $1.75, time 120 s

Reading:

- Asked naturally, the main loop never delegated to `web-native-engineer` (route
  `-`); forced, it cost 2.3x the skill arm and took 3.4x as long for the same
  score.
- The skill arm loaded `web-native` on its own and, for the API questions,
  `web-spec-lookup` after it: the facts removed from the old agent as duplicates
  were still found.
- One rep each: treat single-case differences as noise.
