use super::Painter;
use super::engines::name_engine;
use crate::run::{Findings, Stakes};

pub fn describe_stakes(findings: &Findings, painter: Painter) -> String {
    let stakes = Stakes::read(findings);
    let mut text = String::new();
    for engine in &findings.engines {
        if engine.problem.is_some() {
            let name = name_engine(engine, painter);
            text.push_str(&format!("Left out, nothing goes from it: {name}\n"));
        }
    }
    if stakes.running > 0 {
        text.push_str(&format!(
            "Containers that run now and will be stopped: {}\n",
            stakes.running
        ));
    }
    if let Some(volumes) = say_volumes(&stakes) {
        text.push_str(&format!("{volumes}\n"));
    }
    if stakes.with_a_password > 0 {
        text.push_str(&format!(
            "Commands that run as the administrator, after sudo asks for your password: {}\n",
            stakes.with_a_password
        ));
    }
    if let Some(own_files) = say_own_files(&stakes, painter) {
        text.push_str(&format!("{own_files}\n"));
    }
    text
}

pub fn say_volumes(stakes: &Stakes) -> Option<String> {
    let count = stakes.volumes;
    let sentence = format!("Volumes, which hold data that may exist nowhere else: {count}");
    (count > 0).then_some(sentence)
}

pub fn say_own_files(stakes: &Stakes, painter: Painter) -> Option<String> {
    let size = painter.write_size(stakes.own_files?);
    Some(format!(
        "Own files of the selected containers, lost for good: {size}"
    ))
}
