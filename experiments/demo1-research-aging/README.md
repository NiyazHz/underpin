# Demo 1: files and recorded raw data

Preregistration: `PREREGISTRATION.md`, results: `RESULTS.md` and `replay_results.md`. The scripts are numbered by step in their
docstrings (`select_repos.py` … `truth.py`).

## Kept in German on purpose: the recorded agent outputs

The demo was run in German. What the two agents wrote is measurement data and stays exactly as recorded; translating it would
change the data that the results were computed from.

| File | What it is |
|---|---|
| `conclusions.json` | Agent A's 120 conclusions, as returned (plus the underpin number `nr` added when recording). |
| `predicates.py` | Agent B's predicates (Python), as returned. They were committed and read before the evaluation. |
| `conclusions.json.raw.json`, `predicates.py.raw.json` | The JSON reply of the Claude CLI for each call: session id, usage, cost and the returned text. |

The prompts that produced them were German too. `prompt_a.md` and `prompt_b.md` are English translations; the German originals
are at commit `fabde8e` (`git show fabde8e:demo1/prompt_a.md`). A future run with the translated prompts returns English keys;
the scripts read both.

### Reading the German data

Keys in `conclusions.json`: `auf` = premises (`on`: base facts `#n` and other conclusions `Fnn`), `regel` = rule,
`verfall` = expiry, where `bis:<date>` is today's `until:<date>`.

Names in `predicates.py`: the dict `PRAEDIKATE` = predicates; facts `sterne` = star tier, `lizenz` = license,
`archiviert` = archived; `f.jetzt` = evaluation date ("now"); `tage(a, b)` = days from a to b. `truth.py` maps them.

Three conclusions as examples, with a translation:

| id | German original | English |
|---|---|---|
| F01 | n8n-io/n8n wird aktiv gepflegt (letzter Commit vor höchstens 30 Tagen, Stichtag 2026-07-31). | n8n-io/n8n is actively maintained (last commit at most 30 days ago, reference date 2026-07-31). |
| F41 | ruvnet/ruflo und upstash/context7 haben dieselbe Lizenz (MIT). | ruvnet/ruflo and upstash/context7 have the same license (MIT). |
| F120 | FunnyWolf/Viper ist nicht archiviert, wird aber nicht aktiv gepflegt. | FunnyWolf/Viper is not archived, but it is not actively maintained. |

The conclusions follow a few patterns: "X wird aktiv gepflegt" (X is actively maintained), "X ist archiviert" (X is archived),
"X hat ein Release im Format …" (X has a release in the format …), "X und Y haben dieselbe Lizenz/Sterne-Stufe" (X and Y have the
same license/star tier), "Die Mehrheit der …" (the majority of …).
