use crate::out::words::say_size;
use crate::run::{Findings, Stakes};

pub fn describe_stakes(findings: &Findings) -> String {
    let stakes = Stakes::read(findings);
    let mut text = String::new();
    if stakes.running > 0 {
        text.push_str(&format!(
            "Containers that run now and will be stopped: {}\n",
            stakes.running
        ));
    }
    if stakes.volumes > 0 {
        text.push_str(&format!(
            "Volumes, which hold data that may exist nowhere else: {}\n",
            stakes.volumes
        ));
    }
    if let Some(own_files) = stakes.own_files {
        text.push_str(&format!(
            "Own files of the ticked containers, lost for good: {}\n",
            say_size(own_files)
        ));
    }
    text
}
