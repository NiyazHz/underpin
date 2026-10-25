use clap::{Parser, Subcommand};
use quipu_ledger::model::{Extraktor, Kanal};
use quipu_ledger::ops::{self, Antwort, AuditArgs, Ctx, RunArgs};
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
    },
    /// Aussage buchen
    Claim {
        text: String,
        /// Grundlagen, durch Komma getrennt (#n oder Hash-Präfix)
        #[arg(long, value_delimiter = ',')]
        auf: Vec<String>,
        #[arg(long)]
        art: Option<String>,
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
        #[arg(long)]
        ja: bool,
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
    /// Claude-Code-Hook: liest die Hook-Eingabe von stdin (PostToolUse, PostToolUseFailure, Stop)
    Hook,
    /// Zustände aller oder einer Aussage
    Status { aussage: Option<String> },
    /// Objekt und seine Ereignisse
    Show { objekt: String },
    /// Ereignisse in Reihenfolge
    Log,
    /// Unversehrtheit von Objekten und Log prüfen
    Fsck,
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
    if let Befehl::Init { rueckspiel } = cli.befehl {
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
        Befehl::Claim { text, auf, art } => ops::claim(&ctx, text, &auf, art),
        Befehl::Run {
            aussage,
            exit,
            dateien,
            verfall,
            pruefmittel,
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
        } => ops::derive(&ctx, &aussage, regel, verfall),
        Befehl::Retract { objekt, grund } => ops::retract(&ctx, &objekt, grund),
        Befehl::Audit {
            alle,
            faellig: _,
            trocken,
            ja,
        } => {
            let mut frage = |befehl: &str| {
                if !std::io::stdin().is_terminal() {
                    return false;
                }
                eprint!("Ausführen? {befehl}  [j/N] ");
                let mut s = String::new();
                std::io::stdin().read_line(&mut s).is_ok() && matches!(s.trim(), "j" | "J" | "ja")
            };
            ops::audit(&ctx, AuditArgs { alle, trocken, ja }, &mut frage)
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
        } => {
            let args = quipu_ledger::hook::AttachArgs {
                beobachtung,
                aussage,
                exit: ops::exit_aus(&exit)?,
                dateien,
                verfall,
                pruefmittel: ops::herkunft(&pruefmittel)?,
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
        Befehl::Mcp | Befehl::Hook => unreachable!(),
        Befehl::Status { aussage } => ops::status(&ctx, aussage.as_deref()),
        Befehl::Show { objekt } => ops::show(&ctx, &objekt),
        Befehl::Log => ops::log(&ctx),
        Befehl::Fsck => ops::fsck(&ctx),
    }
}
