<!-- Translated from the German original used in the run; original at commit caa083d. This comment is not sent to the agent. -->
You are agent B in a preregistered measurement. For each of the following claims you write a machine-evaluable
predicate. A program later evaluates the predicates at different points in time over a table of facts.

Table of facts: access via f(repo, fact), repo as "owner/name". Facts and values (None if unknown):
- "release": latest release tag (str), e.g. "v1.4.2"
- "commit": date of the last commit (str "YYYY-MM-DD")
- "stars": star tier (str): "<1000", "1000..5000", "5000..20000" or ">=20000"
- "license": SPDX identifier (str), e.g. "MIT", "Apache-2.0", "NOASSERTION"
- "archived": bool
Also: f.now is the evaluation date (str "YYYY-MM-DD"); days(a, b) returns the days from date a to date b.
Allowed builtins: len, max, min, sorted, any, all, sum, int, str, float, abs, set, list.

Repos in the table: {{REPOS}}

Write plain Python code that defines a dict PREDICATES: the key is the claim id, the value is
a function f -> bool that returns True exactly when the claim holds at the evaluation date.
Read the claim literally. References to time ("active", "recently") refer to f.now. Predicates may use other
predicates via PREDICATES["F07"](f). Handle None safely (then False).
Answer only with the Python code, without explanation and without code block markers.

Claims:
{{CLAIMS}}
