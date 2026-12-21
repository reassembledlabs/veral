//! The commands `veral check`, `veral show`, `veral emit` and `veral lint`, each with `<schema> <data>...`: read the files, run the
//! checks, print the faults (or the pass message, the sentences of `show`, the findings of `lint`, or write the file of `emit`) and
//! give the exit code.
//! Exit 0: every check passed. Exit 1: one or more faults (or, for `lint`, findings). Exit 2: the command cannot run.
use crate::check::check;
use crate::data::{self, DataFile};
use crate::emit::{self, Source};
use crate::fault::Fault;
use crate::lint::lint;
use crate::message::render;
use crate::report::{count, pass_message};
use crate::schema::{self, Schema};
use crate::show::show;
use crate::span::SourceFile;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

const USAGE: &str = "usage: veral check <schema> <data>... [--format text|json]\n       veral show <schema> <data>...\n       veral emit <schema> <data>... --out <path> [--spec <name>]\n       veral lint <schema> <data>... [--all]\n\nlint checks the length of the sentence, banned words, the obligation and the source line, and an adopted outcome that no requirement serves; voice, tense and one thing in each sentence stay a human review.\n\nRun `veral --help` for all commands.";

/// What the command does with files that pass.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Verb {
    Check,
    Show,
    Emit,
    Lint,
}

/// A command line, read: the verb, the files and the options.
struct Invocation<'a> {
    verb: Verb,
    schema: &'a str,
    data: Vec<&'a str>,
    /// `--format json` (`check` only).
    json: bool,
    /// `--out` (`emit` only; always there for it).
    out: Option<&'a str>,
    /// `--spec` (`emit` only).
    spec: Option<&'a str>,
    /// `--all` (`lint` only).
    all: bool,
}

/// Runs the command with its arguments (without the program name) and returns the exit code. The working folder is the one of
/// the process.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_in(Path::new("."), args, out, err)
}

/// Runs the command as `run` does, with `folder` as its working folder: every relative path of the arguments is read and written
/// there, and the rule that the inputs of `veral emit` lie inside the working folder is checked against `folder`. The working
/// folder of the process is neither used nor changed.
pub fn run_in(folder: &Path, args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match command(folder, args, out, err) {
        Ok(code) => code,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            2
        }
    }
}

/// The schema and the data files, read and found to have no fault.
struct Checked {
    schema: Schema,
    files: Vec<DataFile>,
}

/// The value after an option: the next argument, which is not another option.
fn option_value<'a>(rest: &mut std::slice::Iter<'a, String>, name: &str) -> Result<&'a str, String> {
    match rest.next() {
        Some(value) if !value.starts_with("--") => Ok(value),
        _ => Err(format!("veral: {name} needs a value\n{USAGE}")),
    }
}

/// A spec name is one word: it is part of the qualified id `<spec>:<class>:<id>`.
fn check_spec(spec: &str) -> Result<(), String> {
    if spec == "_" {
        return Err(
            "veral: --spec `_` is the name that stands for no spec in a qualified id; choose another name."
                .to_string(),
        );
    }
    if spec.is_empty()
        || spec
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == ':')
    {
        return Err(format!(
            "veral: --spec `{spec}` is not one word; a spec name has no space and no `:`."
        ));
    }
    Ok(())
}

/// Puts the value of an option in its slot; an option given twice is an error.
fn once_only<T>(slot: &mut Option<T>, value: T, name: &str) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err(format!("veral: {name} is given twice"));
    }
    Ok(())
}

/// Reads the command line. `Err` is the message for exit 2.
fn parse(args: &[String]) -> Result<Invocation<'_>, String> {
    let (verb, rest) = args.split_first().ok_or_else(|| USAGE.to_string())?;
    let verb = match verb.as_str() {
        "check" => Verb::Check,
        "show" => Verb::Show,
        "emit" => Verb::Emit,
        "lint" => Verb::Lint,
        _ => return Err(USAGE.to_string()),
    };
    let (mut format, mut out, mut spec, mut all) = (None, None, None, false);
    let mut positional = Vec::new();
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        match (verb, arg.as_str()) {
            (Verb::Check, "--format") => {
                once_only(&mut format, option_value(&mut rest, "--format")?, "--format")?;
            }
            (Verb::Emit, "--out") => once_only(&mut out, option_value(&mut rest, "--out")?, "--out")?,
            (Verb::Emit, "--spec") => once_only(&mut spec, option_value(&mut rest, "--spec")?, "--spec")?,
            (Verb::Lint, "--all") => all = true,
            (_, option) if option.starts_with("--") => {
                return Err(format!(
                    "veral: `{option}` is not an option of this command\n{USAGE}"
                ));
            }
            _ => positional.push(arg.as_str()),
        }
    }
    let json = match format {
        None | Some("text") => false,
        Some("json") => true,
        Some(other) => return Err(format!("veral: --format is text or json, not `{other}`")),
    };
    if let Some(spec) = spec {
        check_spec(spec)?;
    }
    if verb == Verb::Emit && out.is_none() {
        return Err("veral: veral emit needs --out <path>; there is no default path, so no older file can be read as current.".to_string());
    }
    let [schema, data @ ..] = positional.as_slice() else {
        return Err(USAGE.to_string());
    };
    if data.is_empty() {
        return Err(USAGE.to_string());
    }
    Ok(Invocation {
        verb,
        schema,
        data: data.to_vec(),
        json,
        out,
        spec,
        all,
    })
}

/// `Err` is a reason the command cannot run (exit 2).
fn command(folder: &Path, args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> Result<u8, String> {
    // a failed emit must not leave an older file that could be read as current, so the file goes before anything else is
    // refused, even a bad argument
    clear_out_named_in(folder, args)?;
    let invocation = parse(args)?;
    let (sources, bytes): (Vec<SourceFile>, Vec<Vec<u8>>) = std::iter::once(invocation.schema)
        .chain(invocation.data.iter().copied())
        .map(|path| read(folder, path))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();
    let checked = match check_sources(&sources) {
        Ok(checked) => checked,
        Err(faults) => {
            if invocation.json {
                let _ = write!(out, "{}", faults_json(&faults, &sources)?);
            } else {
                print_faults(&faults, &sources, err);
            }
            return Ok(1);
        }
    };
    if checked.files.iter().all(|data| data.blocks.is_empty()) {
        return Err("veral: no item found in the data files; a check of nothing is not a pass.".to_string());
    }
    let text = match invocation.verb {
        Verb::Check if invocation.json => faults_json(&[], &sources)?,
        Verb::Check => pass_message(&checked.schema, &checked.files),
        Verb::Show => show(&checked.schema, &checked.files)?,
        Verb::Emit => return emit_command(folder, &invocation, &checked, &sources, &bytes, out),
        Verb::Lint => return lint_command(&invocation, &checked, &sources, out, err),
    };
    if text.is_empty() {
        let _ = writeln!(
            err,
            "veral: no Requirement found in the data files; a show of nothing is not a pass."
        );
        return Ok(1);
    }
    let _ = write!(out, "{text}");
    Ok(0)
}

/// `veral emit`: writes the file named by `--out`.
fn emit_command(
    folder: &Path,
    invocation: &Invocation<'_>,
    checked: &Checked,
    sources: &[SourceFile],
    bytes: &[Vec<u8>],
    out: &mut dyn Write,
) -> Result<u8, String> {
    let (Some(path), Some(schema_source)) = (invocation.out, sources.first()) else {
        return Err(USAGE.to_string());
    };
    if invocation.spec.is_none() && checked.schema.class("Requirement").is_some() {
        return Err(
            "veral: this schema has a class Requirement, so `veral emit` needs --spec <name>.".to_string(),
        );
    }
    let data_sources = recorded_sources(folder, &invocation.data, bytes.get(1..).unwrap_or_default())?;
    let text = emit::emit(
        &checked.schema,
        schema_source,
        &checked.files,
        &data_sources,
        invocation.spec,
    )?;
    write_whole(folder, path, &text)?;
    let items: usize = checked.files.iter().map(|data| data.blocks.len()).sum();
    let _ = writeln!(out, "wrote {path}: {}", count(items, "item"));
    Ok(0)
}

/// `veral lint`: the findings on standard output; exit 1 when there is one.
fn lint_command(
    invocation: &Invocation<'_>,
    checked: &Checked,
    sources: &[SourceFile],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    let linted = lint(&checked.schema, &checked.files, sources, invocation.all)?;
    if linted.requirements == 0 && linted.outcomes == 0 {
        let _ = writeln!(
            err,
            "veral: no Requirement to lint in the data files (without --all only approved requirements are linted); a lint of nothing is not a pass."
        );
        return Ok(1);
    }
    let _ = write!(out, "{}", linted.text);
    Ok(u8::from(linted.findings > 0))
}

/// Writes a temporary file in the folder of `path`, then renames it over `path`, so that a reader sees the old file or the whole
/// new one, never a part of it.
fn write_whole(folder: &Path, path: &str, text: &str) -> Result<(), String> {
    let temporary = folder.join(format!("{path}.veral-tmp-{}", std::process::id()));
    let written =
        std::fs::write(&temporary, text).and_then(|()| std::fs::rename(&temporary, folder.join(path)));
    written.map_err(|reason| {
        let _ = std::fs::remove_file(&temporary);
        format!("veral: cannot write `{path}`: {reason}")
    })
}

/// For `veral emit`, removes the older file that `--out` names before any argument is refused. The inputs are the words that are
/// not options or their values; a command line that is not an emit one is left alone.
fn clear_out_named_in(folder: &Path, args: &[String]) -> Result<(), String> {
    let [verb, rest @ ..] = args else {
        return Ok(());
    };
    if verb != "emit" {
        return Ok(());
    }
    let (mut out, mut inputs) = (None, Vec::new());
    let mut words = rest.iter().peekable();
    while let Some(word) = words.next() {
        if matches!(word.as_str(), "--out" | "--spec" | "--format") {
            let value = words.next_if(|value| !value.starts_with("--"));
            if word == "--out" && out.is_none() {
                out = value.map(String::as_str);
            }
        } else if !word.starts_with("--") {
            inputs.push(word.as_str());
        }
    }
    out.map_or(Ok(()), |path| clear_out(folder, path, &inputs))
}

/// Whether the file at `path` (a link is followed) is a veral-spec file: JSON with a `format` that starts `veral-spec/`.
fn is_spec_file(path: &Path) -> bool {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| {
            value["format"]
                .as_str()
                .map(|format| format.starts_with("veral-spec/"))
        })
        .unwrap_or(false)
}

/// Removes the older emit that `--out` names. Only a veral-spec file is removed: a directory, a file that is not one, and a link to
/// either are refused and left as they are. A file that is one of the inputs is refused first.
fn clear_out(folder: &Path, path: &str, inputs: &[&str]) -> Result<(), String> {
    let real_path = folder.join(path);
    if std::fs::symlink_metadata(&real_path).is_err() {
        return Ok(());
    }
    if let Ok(target) = std::fs::canonicalize(&real_path)
        && inputs
            .iter()
            .any(|input| std::fs::canonicalize(folder.join(input)).is_ok_and(|each| each == target))
    {
        return Err(format!(
            "veral: `{path}` is an input file; --out names the file to write, so it is not removed."
        ));
    }
    if !is_spec_file(&real_path) {
        return Err(format!(
            "veral: `{path}` is not a veral-spec file, so --out will not replace it. Name another file, or remove this one yourself."
        ));
    }
    match std::fs::remove_file(&real_path) {
        Err(reason) if reason.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("veral: cannot remove `{path}`: {reason}"))
        }
        _ => Ok(()),
    }
}

/// The data files as the output records them: the name relative to the working folder, with its bytes. A file outside the
/// working folder is refused, so that the output holds no absolute path and no `..`.
fn recorded_sources(working: &Path, paths: &[&str], bytes: &[Vec<u8>]) -> Result<Vec<Source>, String> {
    let folder = std::fs::canonicalize(working)
        .map_err(|reason| format!("veral: cannot find the working folder: {reason}"))?;
    paths
        .iter()
        .zip(bytes)
        .map(|(path, bytes)| {
            let real = std::fs::canonicalize(working.join(path))
                .map_err(|reason| format!("veral: cannot read `{path}`: {reason}"))?;
            let inside = real.strip_prefix(&folder).map_err(|_| {
                format!("veral: `{path}` is outside the working folder; emit records file names relative to it. Run veral from a folder that holds the data files.")
            })?;
            Ok(Source {
                file: relative_name(inside),
                bytes: bytes.clone(),
            })
        })
        .collect()
}

/// The path with `/` between its parts, whatever the system.
fn relative_name(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// The faults of `check --format json`: `{format, ok, faults: [{code, file, line, column, message}]}`.
fn faults_json(faults: &[Fault], sources: &[SourceFile]) -> Result<String, String> {
    let listed: Vec<Value> = faults
        .iter()
        .map(|fault| {
            let message: Vec<&str> = std::iter::once(fault.sentence.as_str())
                .chain(fault.notes.iter().map(String::as_str))
                .collect();
            json!({
                "code": fault.check.name(),
                "file": sources.get(fault.file).map_or("", |source| source.name.as_str()),
                "line": fault.span.line,
                "column": fault.span.col,
                "message": message.join("\n"),
            })
        })
        .collect();
    let mut text = serde_json::to_string_pretty(&json!({
        "format": "veral-check/1",
        "ok": listed.is_empty(),
        "faults": listed,
    }))
    .map_err(|reason| format!("veral: cannot write the faults as JSON: {reason}"))?;
    text.push('\n');
    Ok(text)
}

fn print_faults(faults: &[Fault], sources: &[SourceFile], err: &mut dyn Write) {
    for fault in faults {
        if let Some(source) = sources.get(fault.file) {
            let _ = writeln!(err, "{}\n", render(fault, source));
        }
    }
    let files_with_faults = faults
        .iter()
        .map(|fault| fault.file)
        .collect::<BTreeSet<_>>()
        .len();
    let _ = writeln!(
        err,
        "{} in {}.",
        count(faults.len(), "problem"),
        count(files_with_faults, "file")
    );
}

/// A file as text, with its bytes (the output hashes the bytes that were checked, not a second read).
fn read(folder: &Path, path: &str) -> Result<(SourceFile, Vec<u8>), String> {
    let bytes = std::fs::read(folder.join(path))
        .map_err(|reason| format!("veral: cannot read `{path}`: {reason}"))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| format!("veral: cannot read `{path}`: stream did not contain valid UTF-8"))?;
    Ok((SourceFile::new(path, text), bytes))
}

/// The schema and the data read, or the faults of the files (the schema is the first file). A schema that has faults is not
/// used to check data.
fn check_sources(sources: &[SourceFile]) -> Result<Checked, Vec<Fault>> {
    let Some((schema_source, data_sources)) = sources.split_first() else {
        return Err(Vec::new());
    };
    let schema = schema::load(0, schema_source)?;
    let files: Vec<DataFile> = data_sources
        .iter()
        .enumerate()
        .map(|(index, source)| data::load(index + 1, source))
        .collect();
    let faults = check(&schema, &files, sources);
    if faults.is_empty() {
        Ok(Checked { schema, files })
    } else {
        Err(faults)
    }
}
