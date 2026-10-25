use clap::{Parser, Subcommand};
use quipu_ledger::model::{Extraktor, Kanal};
use quipu_ledger::ops::{self, Antwort, AuditArgs, AusgabeWunsch, Ctx, RunArgs};
use quipu_ledger::store::{self, Ergebnis, Fehler};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "quipu",
    version,
    about = "Git für Wissen: Aussagen, Belege, Abhängigkeiten"
)]
struct Cli {
    /// Ausgabe als JSON
    #[arg(long, global = true)]
    json: bool,
    /// Autor der Buchung (Standard: $QUIPU_AUTOR, sonst $USER)
    #[arg(long, global = true)]
    autor: Option<String>,
    /// Uhrzeit setzen (nur Rückspielbuch), RFC 3339 oder YYYY-MM-DD
    #[arg(long, global = true, env = "QUIPU_JETZT")]
    jetzt: Option<String>,
    /// Quellen aus Archiv statt Netz (nur Rückspielbuch)
    #[arg(long, global = true, env = "QUIPU_ARCHIV")]
    archiv: Option<PathBuf>,
    #[command(subcommand)]
    befehl: Befehl,
}

#[derive(Subcommand)]
enum Befehl {
    /// Buch im aktuellen Verzeichnis anlegen
    Init {
        /// Rückspielbuch: erlaubt --jetzt und --archiv
        #[arg(long)]
        rueckspiel: bool,
        /// projektlokale .mcp.json und .claude/settings.json (Hooks) zusammenführen; zeigt erst einen Diff
        #[arg(long)]
        claude: bool,
        /// mit --claude: wirklich schreiben
        #[arg(long, requires = "claude")]
        ja: bool,
        /// mit --claude: Pfad dieser Binary statt `quipu` eintragen (wenn der PATH fehlt, z. B. fish)
        #[arg(long, requires = "claude")]
        absolut: bool,
        /// mit --claude: Hook legt Befehlsausgaben ab (für attach mit Ausgabe-Abgleich). Risiko: Ausgaben können Geheimnisse enthalten
        #[arg(long, requires = "claude")]
        ausgaben_merken: bool,
    },
    /// Aussage buchen
    Claim {
        text: String,
        /// Grundlagen, durch Komma getrennt (#n oder Hash-Präfix)
        #[arg(long, value_delimiter = ',')]
        auf: Vec<String>,
        #[arg(long)]
        art: Option<String>,
        /// nicht buchen, wenn eine Grundlage nicht grün ist (Exit 2)
        #[arg(long)]
        streng: bool,
    },
    /// Befehl ausführen und als Beleg buchen
    Run {
        aussage: String,
        /// Erwarteter Exit-Code: Zahl oder `ungleich0`
        #[arg(long, default_value = "0")]
        exit: String,
        /// Dateimuster, deren Hashes zum Beleg gehören (Verfall `dateien`); mehrere mit Komma oder wiederholt
        #[arg(long, value_delimiter = ',')]
        dateien: Vec<String>,
        #[arg(long)]
        verfall: Option<String>,
        #[arg(long, default_value = "unbekannt")]
        pruefmittel: String,
        #[command(flatten)]
        ausgabe: AusgabeOpt,
        #[arg(last = true, required = true)]
        argv: Vec<String>,
    },
    /// Quelle abrufen und als Beleg buchen
    Cite {
        aussage: String,
        url: String,
        #[arg(
            long,
            conflicts_with = "json_pfad",
            required_unless_present = "json_pfad"
        )]
        zitat: Option<String>,
        #[arg(long = "json-pfad", value_name = "PFAD")]
        json_pfad: Option<String>,
        #[arg(long, value_delimiter = ',', requires = "json_pfad")]
        stufen: Vec<f64>,
        #[arg(long, requires = "json_pfad")]
        datum_tag: bool,
        #[arg(long)]
        verfall: Option<String>,
        #[arg(long, default_value = "unbekannt")]
        pruefmittel: String,
    },
    /// Ableitungsbeleg buchen (Aussage braucht Grundlagen)
    Derive {
        aussage: String,
        #[arg(long)]
        regel: String,
        /// Standard nie; bis:<datum> für zeitgebundene Folgerungen
        #[arg(long)]
        verfall: Option<String>,
        /// nicht buchen, wenn eine Grundlage nicht grün ist (Exit 2)
        #[arg(long)]
        streng: bool,
    },
    /// Aussage oder einzelnen Beleg stornieren
    Retract {
        objekt: String,
        #[arg(long)]
        grund: String,
    },
    /// Belege neu prüfen (Standard: nur fällige)
    Audit {
        /// alle aktiven Belege statt nur fälliger
        #[arg(long, conflicts_with = "faellig")]
        alle: bool,
        /// nur fällige (Standard)
        #[arg(long)]
        faellig: bool,
        /// nichts ausführen oder abrufen, nur berichten
        #[arg(long)]
        trocken: bool,
        /// Befehle aus CLI-Belegen ohne Rückfrage ausführen (nie für mcp/hook-Belege)
        #[arg(long, conflicts_with = "nur_erlaubt")]
        ja: bool,
        /// nur Befehle aus .quipu/erlaubt ausführen, nie nachfragen (Git-Hook, watch)
        #[arg(long)]
        nur_erlaubt: bool,
        /// Quellen nicht abrufen
        #[arg(long)]
        ohne_netz: bool,
        /// Exit 1, wenn eine Prüfung fehlschlägt
        #[arg(long)]
        streng: bool,
    },
    /// Begründung eines Zustands
    Why { aussage: String },
    /// Vom Hook beobachtete Befehle (@n)
    Beobachtungen {
        #[arg(long, default_value = "20")]
        anzahl: usize,
    },
    /// Beobachtung @n als Befehlsbeleg an eine Aussage heften
    Attach {
        beobachtung: String,
        aussage: String,
        #[arg(long, default_value = "0")]
        exit: String,
        /// Dateimuster wie bei `run`
        #[arg(long, value_delimiter = ',')]
        dateien: Vec<String>,
        #[arg(long)]
        verfall: Option<String>,
        #[arg(long, default_value = "unbekannt")]
        pruefmittel: String,
        #[command(flatten)]
        ausgabe: AusgabeOpt,
    },
    /// Graph als DOT oder eigenständige HTML-Datei
    Graph {
        #[arg(long, conflicts_with = "html", required_unless_present = "html")]
        dot: bool,
        #[arg(long)]
        html: bool,
        /// in Datei schreiben statt auf stdout
        #[arg(long, short = 'o')]
        ausgabe: Option<PathBuf>,
    },
    /// MCP-Server über stdio (für Claude Code u. a.)
    Mcp,
    /// Web-Oberfläche auf 127.0.0.1 (nur lesend)
    Serve {
        /// Port (0: frei wählen)
        #[arg(long, default_value = "7878")]
        port: u16,
    },
    /// Claude-Code-Hook: liest die Hook-Eingabe von stdin (SessionStart, PostToolUse, PostToolUseFailure, Stop)
    Hook,
    /// Hooks außerhalb von Claude Code einrichten
    Hooks {
        #[command(subcommand)]
        was: HooksBefehl,
    },
    /// Arbeitsbaum beobachten und fällige Belege neu prüfen (nur Allowlist)
    Watch {
        /// so lange muss der Baum nach einer Änderung still sein
        #[arg(long, default_value = "2s")]
        ruhe: String,
        /// Quellen nicht abrufen
        #[arg(long)]
        ohne_netz: bool,
    },
    /// Zwischenspeicher für Befehlsausgaben
    Cache {
        #[command(subcommand)]
        was: CacheBefehl,
    },
    /// Zustände aller oder einer Aussage
    Status { aussage: Option<String> },
    /// Objekt und seine Ereignisse
    Show { objekt: String },
    /// Ereignisse in Reihenfolge
    Log,
    /// Unversehrtheit von Objekten und Log prüfen
    Fsck,
}

#[derive(Subcommand)]
enum HooksBefehl {
    /// pre-commit-Hook: `quipu audit --nur-erlaubt` vor jedem Commit
    InstallGit {
        /// Commit abbrechen, wenn eine Prüfung fehlschlägt (Standard: nur melden)
        #[arg(long)]
        blockieren: bool,
    },
}

#[derive(Subcommand)]
enum CacheBefehl {
    /// alle abgelegten Ausgaben löschen
    Leeren,
}

/// Höchstens eine Erwartung an die Ausgabe (run, attach)
#[derive(clap::Args)]
struct AusgabeOpt {
    /// Ausgabe (stdout + stderr) muss den Text enthalten (Leerraum zusammengefasst)
    #[arg(long, value_name = "TEXT")]
    ausgabe_enthaelt: Option<String>,
    /// Ausgabe muss auf das Muster passen (zeilenweise ^ und $)
    #[arg(long, value_name = "MUSTER")]
    ausgabe_regex: Option<String>,
    /// Ausgabe muss gleich bleiben (Hash beim Buchen)
    #[arg(long)]
    ausgabe_gleich: bool,
}

impl AusgabeOpt {
    fn wunsch(self) -> Result<Option<AusgabeWunsch>, Fehler> {
        AusgabeWunsch::aus(
            self.ausgabe_enthaelt,
            self.ausgabe_regex,
            self.ausgabe_gleich,
        )
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    let hook = matches!(cli.befehl, Befehl::Hook);
    match ausfuehren(cli) {
        Ok(a) => {
            let mut o = std::io::stdout().lock();
            let _ = if hook {
                // Hook: nur JSON oder gar nichts auf stdout
                if a.text.is_empty() {
                    Ok(())
                } else {
                    writeln!(o, "{}", a.text)
                }
            } else if json {
                writeln!(o, "{}", a.json)
            } else {
                writeln!(o, "{}", a.text)
            };
            ExitCode::from(a.code)
        }
        Err(Fehler(m)) => {
            eprintln!("quipu: {m}");
            ExitCode::from(if hook { 0 } else { 1 })
        }
    }
}

fn ausfuehren(cli: Cli) -> Ergebnis<Antwort> {
    let hier = std::env::current_dir()?;
    if let Befehl::Init {
        rueckspiel,
        claude: true,
        ja,
        absolut,
        ausgaben_merken,
    } = cli.befehl
    {
        return quipu_ledger::einrichten::init_claude(
            &hier,
            quipu_ledger::einrichten::Optionen {
                rueckspiel,
                ja,
                absolut,
                ausgaben_merken,
            },
        );
    }
    if let Befehl::Init { rueckspiel, .. } = cli.befehl {
        let neu = store::init(&hier, rueckspiel)?;
        let t = if neu {
            "Buch angelegt"
        } else {
            "Buch existiert bereits, nichts geändert"
        };
        return Ok(Antwort {
            code: 0,
            text: format!("{t}: {}", hier.join(store::VERZ).display()),
            json: serde_json::json!({ "neu": neu }),
        });
    }
    if let Befehl::Hook = cli.befehl {
        // Ein Hook darf Claude Code nie stören: Fehler nur auf stderr, Exit immer 0 (siehe main)
        let mut eingabe = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut eingabe)?;
        let payload: serde_json::Value =
            serde_json::from_str(&eingabe).map_err(|e| Fehler(format!("Hook-Eingabe: {e}")))?;
        let aus = quipu_ledger::hook::hook(&payload)?;
        return Ok(Antwort {
            code: 0,
            text: aus.as_ref().map(|v| v.to_string()).unwrap_or_default(),
            json: aus.unwrap_or(serde_json::Value::Null),
        });
    }
    if let Befehl::Mcp = cli.befehl {
        let sitzung = std::env::var("CLAUDE_CODE_SESSION_ID").ok();
        let autor = cli
            .autor
            .clone()
            .unwrap_or_else(|| quipu_ledger::hook::autor_aus_sitzung(sitzung.as_deref()));
        quipu_ledger::mcp::Server::neu(hier, autor, cli.jetzt, cli.archiv).laufen()?;
        std::process::exit(0);
    }
    let autor = cli
        .autor
        .or_else(|| std::env::var("QUIPU_AUTOR").ok())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_else(|| "unbekannt".into());
    let ctx = Ctx::oeffnen(&hier, autor, Kanal::Cli, cli.jetzt, cli.archiv)?;
    match cli.befehl {
        Befehl::Init { .. } => unreachable!(),
        Befehl::Claim {
            text,
            auf,
            art,
            streng,
        } => ops::claim(&ctx, text, &auf, art, streng),
        Befehl::Run {
            aussage,
            exit,
            dateien,
            verfall,
            pruefmittel,
            ausgabe,
            argv,
        } => {
            let cwd = hier
                .strip_prefix(&ctx.wurzel)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let cwd = if cwd.is_empty() { ".".to_string() } else { cwd };
            let args = RunArgs {
                aussage,
                exit: ops::exit_aus(&exit)?,
                dateien,
                verfall,
                pruefmittel: ops::herkunft(&pruefmittel)?,
                cwd,
                argv,
                ausgabe: ausgabe.wunsch()?,
            };
            let (a, ausgabe) = ops::run(&ctx, args)?;
            let _ = std::io::stderr().write_all(&ausgabe);
            Ok(a)
        }
        Befehl::Cite {
            aussage,
            url,
            zitat,
            json_pfad,
            stufen,
            datum_tag,
            verfall,
            pruefmittel,
        } => {
            let x = match (zitat, json_pfad) {
                (Some(text), _) => Extraktor::Zitat { text },
                (None, Some(pfad)) => Extraktor::Json {
                    pfad,
                    stufen: (!stufen.is_empty()).then_some(stufen),
                    datum_tag,
                },
                (None, None) => return Err(Fehler("--zitat oder --json-pfad nötig".into())),
            };
            ops::cite(
                &ctx,
                &aussage,
                url,
                x,
                verfall,
                ops::herkunft(&pruefmittel)?,
            )
        }
        Befehl::Derive {
            aussage,
            regel,
            verfall,
            streng,
        } => ops::derive(&ctx, &aussage, regel, verfall, streng),
        Befehl::Retract { objekt, grund } => ops::retract(&ctx, &objekt, grund),
        Befehl::Audit {
            alle,
            faellig: _,
            trocken,
            ja,
            nur_erlaubt,
            ohne_netz,
            streng,
        } => {
            let mut frage = |befehl: &str| {
                if !std::io::stdin().is_terminal() {
                    return false;
                }
                eprint!("Ausführen? {befehl}  [j/N] ");
                let mut s = String::new();
                std::io::stdin().read_line(&mut s).is_ok() && matches!(s.trim(), "j" | "J" | "ja")
            };
            ops::audit(
                &ctx,
                AuditArgs {
                    alle,
                    trocken,
                    ja,
                    nur_erlaubt,
                    ohne_netz,
                    streng,
                },
                &mut frage,
            )
        }
        Befehl::Why { aussage } => ops::why(&ctx, &aussage),
        Befehl::Beobachtungen { anzahl } => quipu_ledger::hook::beobachtungen(&ctx, anzahl),
        Befehl::Attach {
            beobachtung,
            aussage,
            exit,
            dateien,
            verfall,
            pruefmittel,
            ausgabe,
        } => {
            let args = quipu_ledger::hook::AttachArgs {
                beobachtung,
                aussage,
                exit: ops::exit_aus(&exit)?,
                dateien,
                verfall,
                pruefmittel: ops::herkunft(&pruefmittel)?,
                ausgabe: ausgabe.wunsch()?,
            };
            quipu_ledger::hook::attach(&ctx, args)
        }
        Befehl::Graph {
            dot: _,
            html,
            ausgabe,
        } => {
            let a = ops::graph(&ctx, html)?;
            match ausgabe {
                Some(p) => {
                    std::fs::write(&p, &a.text)?;
                    Ok(Antwort {
                        code: 0,
                        text: format!("geschrieben: {}", p.display()),
                        json: a.json,
                    })
                }
                None => Ok(a),
            }
        }
        Befehl::Serve { port } => {
            quipu_ledger::serve::starten(quipu_ledger::serve::Optionen {
                wurzel: ctx.wurzel.clone(),
                port,
                jetzt_fest: ctx.zeit_gesetzt.then_some(ctx.jetzt),
            })?;
            Ok(Antwort {
                code: 0,
                text: String::new(),
                json: serde_json::Value::Null,
            })
        }
        Befehl::Hooks {
            was: HooksBefehl::InstallGit { blockieren },
        } => quipu_ledger::wache::install_git(&ctx.wurzel, blockieren),
        Befehl::Watch { ruhe, ohne_netz } => {
            match quipu_ledger::wache::watch(&ctx, &ruhe, ohne_netz)? {}
        }
        Befehl::Cache {
            was: CacheBefehl::Leeren,
        } => {
            let n = quipu_ledger::pruefen::cache_leeren(&ctx.wurzel)?;
            Ok(Antwort {
                code: 0,
                text: format!("{n} abgelegte Ausgabe(n) gelöscht"),
                json: serde_json::json!({ "geloescht": n }),
            })
        }
        Befehl::Mcp | Befehl::Hook => unreachable!(),
        Befehl::Status { aussage } => ops::status(&ctx, aussage.as_deref()),
        Befehl::Show { objekt } => ops::show(&ctx, &objekt),
        Befehl::Log => ops::log(&ctx),
        Befehl::Fsck => ops::fsck(&ctx),
    }
}
