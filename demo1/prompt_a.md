<!-- Translated from the German original used in the run; original at commit caa083d. This comment is not sent to the agent. -->
You are agent A in a preregistered measurement. You get base facts about public GitHub repositories as of {{T0}} (that is "today").
Each fact has a number #n. You must not use other facts or world knowledge.

Task: write exactly {{COUNT}} conclusions. A conclusion is a claim that follows from one or more facts
(or from other conclusions of yours) and is true today. The conclusions should be varied:
- single repos ("X is actively maintained", "X has a release in the format YYYY.M.D"),
- comparisons ("X has a higher star tier than Y", "X and Y have the same license"),
- aggregates over several repos ("The majority of repos with a release are MIT-licensed"),
- at least {{CHAINS}} conclusions that rest on other conclusions.
At least half must depend on a fact that changes (release, last commit, star tier).

For each conclusion give:
- "id": "F01", "F02", …
- "text": the claim in English, unambiguous and checkable, with the full repo names.
- "on": list of ALL facts (#n) and conclusions (F-id) it rests on.
- "rule": one sentence on why it follows from them.
- "expiry": only if the claim becomes false merely by the passage of time, e.g. "actively maintained = last commit at most 30 days ago":
  then "until:YYYY-MM-DD" (the date from which it no longer holds without a new commit). Otherwise leave it out.

Answer only with a JSON array of these objects, without explanation and without code block markers.

Base facts:
{{FACTS}}
