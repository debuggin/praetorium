use officina::run;

const USAGE: &str = "officina           starts it and says its address
officina --open    opens it in the browser as well; if it runs already, only opens it
officina board NAME opens the named board in its own window
officina stop      ends it";

fn main() -> std::process::ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run::start(run::Open::Quiet),
        ["--open"] => run::start(run::Open::Browser),
        ["board", name] => run::start(run::Open::Board(name.into())),
        ["stop"] => run::stop(),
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
