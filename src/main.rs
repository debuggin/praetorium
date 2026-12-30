use praetorium::run;

const USAGE: &str = "praetorium             starts it and says its address
praetorium --open      opens it in the browser as well; if it runs already, only opens it
praetorium board NAME opens the named board in its own window
praetorium --data FOLDER board NAME
                       the same, with the data in that folder
praetorium --port PORT board NAME
                       the same, from the one at that port of this machine, such as one in a container
praetorium stop        ends it
praetorium install     puts this program into .praetorium in your home; one that runs hands over to it
praetorium uninstall   takes it out of there again, and leaves your data
praetorium --version   shows the version of Praetorium";

fn main() -> std::process::ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run::start(run::Open::Quiet, run::Which::Usual),
        ["--open"] => run::start(run::Open::Browser, run::Which::Usual),
        ["board", name] => run::start(run::Open::Board(name.into()), run::Which::Usual),
        ["--data", folder, "board", name] => run::start(run::Open::Board(name.into()), run::Which::On(folder.into())),
        ["--port", port, "board", name] => match port.parse() {
            Ok(port) => run::start(run::Open::Board(name.into()), run::Which::At(port)),
            Err(_) => Err(format!("{port} is no port.")),
        },
        #[cfg(windows)]
        ["--data", folder, praetorium::webview::WORD, base, id] => praetorium::webview::run(folder.as_ref(), base, id),
        ["stop"] => run::stop(),
        ["install"] => praetorium::install::install(),
        ["uninstall"] => praetorium::install::uninstall(),
        ["--version"] => {
            println!("praetorium {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["docker-https"] if std::env::var_os("PRAETORIUM_CONTAINER").is_some() => docker_https(),
        ["docker-health"] if std::env::var_os("PRAETORIUM_CONTAINER").is_some() => run::health(),
        _ => Err(USAGE.to_string()),
    };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Let run.sh ask the same TOML reader which folders to mount from the Docker host.
fn docker_https() -> Result<(), String> {
    let data = std::env::var_os(praetorium::settings::DATA).ok_or("No Docker data folder")?;
    let settings = praetorium::settings::Settings::read(std::path::Path::new(&data))?;
    let mut previous = None;
    for file in [settings.certificate, settings.key].into_iter().flatten() {
        let Some(dir) = file.parent() else { continue };
        if !dir.is_absolute()
            || dir.parent().is_none()
            || dir.to_string_lossy().contains([',', '\n', '\r', '"'])
            || dir.components().any(|part| part == std::path::Component::ParentDir)
        {
            return Err("Give the certificate and key absolute paths in their own Linux folder.".into());
        }
        if previous.as_deref() != Some(dir) {
            previous = Some(dir.to_owned());
            println!("{}", dir.display());
        }
    }
    Ok(())
}
