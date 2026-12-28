use officina::run;

const USAGE: &str = "officina              starts it and opens it in the browser; if it runs already, only opens it
officina --no-open    starts it without a browser
officina stop         ends it";

fn main() -> std::process::ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run::start(true),
        ["--no-open"] => run::start(false),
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
