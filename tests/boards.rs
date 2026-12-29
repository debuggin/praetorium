use praetorium::boards::Boards;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

#[test]
fn two_windows_a_restart_a_copy_and_a_damaged_file() {
    let data = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("boards-{}", std::process::id()));
    let other = data.join("other");
    fs::create_dir_all(&other).unwrap();
    let file = data.join("boards.toml");
    let save = |change: Value| Boards::change(&data, serde_json::from_value(change).unwrap());
    let left = json!({"id":"a", "name":"Across"});
    let right = json!({"id":"b", "name":"Upright", "cards":[{"source":"waiting", "x":0,"y":0,"w":6,"h":8}]});
    std::thread::scope(|scope| {
        scope.spawn(|| save(json!({"board":left})).unwrap());
        scope.spawn(|| save(json!({"board":right})).unwrap());
    });
    let new = json!({"id":"b", "name":"On deck","shelf":["list:tasks?q=ferry","graph:objects?from=task:p-5tb8e","chart:cpu"],
        "pages":["plugin:pier/water","plugin:pier/wind"], "screen":{"name":"Corsair Xeneon Edge","width":2560,"height":720}});
    save(json!({"was":right,"board":new})).unwrap();
    assert!(save(json!({"was":right})).unwrap_err().contains("another window"));
    assert!(save(json!({"board":{"id":"c","name":"on deck"}})).is_err());
    let copy = other.join("boards.toml");
    fs::copy(&file, &copy).unwrap();
    let all = Boards::read(&other).unwrap();
    assert_eq!(all.boards.len(), 2);
    assert!(all.boards.iter().any(|b| b.name == "On deck"));
    assert_eq!(json!(all), json!(Boards::read(&data).unwrap()));
    let text = fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches("screen").count(), 1, "{text}");
    assert_eq!(text.matches("pages").count(), 1, "only a board that has further pages names them: {text}");
    assert!(text.find("plugin:pier/water").unwrap() < text.find("plugin:pier/wind").unwrap(), "in their order");
    fs::write(&file, text.replace("name = \"On deck\"\n", "name = \"On deck\"\nmain = true\n")).unwrap();
    assert!(fs::read_to_string(&file).unwrap().contains("main = true"));
    assert_eq!(json!(Boards::read(&data).unwrap()), json!(all), "a file of before is read, and its switch is let go");
    assert_eq!(json!(all)["boards"].as_array().unwrap().iter().find(|b| b["id"] == "b").unwrap()["screen"]["width"], 2560);
    assert_eq!(save(json!({"was":left})).unwrap().boards.len(), 1);
    for bad in [
        "",
        "[boards",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\nshelf=['list:other']",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\nshelf=['graph:objects']",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\nshelf=['chart:weather']",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\nscreen={name='Edge',width=0,height=720}",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\npages=['day']",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\npages=['plugin:pier']",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\npages=['plugin:pier/water','plugin:pier/water']",
        "version = 2\nboards = []",
        "version = 1\nboards = []\nextra = true",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\ncards=[{source='day',x=1,y=0,w=12,h=2}]",
        "version = 1\n[[boards]]\nid='a'\nname='Pier'\ncards=[{source='day',x=0,y=0,w=6,h=6},{source='crew',x=5,y=5,w=6,h=6}]",
    ] {
        fs::write(&file, bad).unwrap();
        assert!(save(json!({"board":left})).unwrap_err().contains("boards.toml"));
        assert_eq!(fs::read_to_string(&file).unwrap(), bad);
    }
    fs::remove_dir_all(data).unwrap();
}
