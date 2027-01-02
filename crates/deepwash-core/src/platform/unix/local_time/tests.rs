use std::env;
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

use super::write_local_time;

const MADE_UP_ZONE: &str = "MADEUP-05:30";
const INSIDE: &str = "DEEPWASH_TEST_IN_A_MADE_UP_ZONE";

#[test]
fn the_time_is_the_one_of_the_time_zone_of_the_person_also_beside_other_threads() {
    if env::var_os(INSIDE).is_some() {
        let moment = UNIX_EPOCH + Duration::from_secs(1_093_991_528);
        std::thread::scope(|scope| {
            let other = scope.spawn(|| write_local_time(moment));
            assert_eq!(write_local_time(moment), other.join().unwrap());
        });
        let written = write_local_time(moment).unwrap();
        assert_eq!(written, "2004-09-01T04:02:08");
        return;
    }
    let name = module_path!().split_once("::").unwrap().1;
    let name = format!(
        "{name}::the_time_is_the_one_of_the_time_zone_of_the_person_also_beside_other_threads"
    );
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", &name])
        .env(INSIDE, "1")
        .env("TZ", MADE_UP_ZONE)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}"
    );
}
