use std::path::Path;

use crate::providers::uninstall::findings::Findings;
use crate::providers::uninstall::{LeftAlone, Leftover, LeftoverKind, Tie, WhenItGoes};

fn offer(findings: &mut Findings) {
    findings.offer(Leftover {
        path: "/home/lena/snap/draw".into(),
        kind: LeftoverKind::Data,
        tie: Tie::Identifier,
        goes: WhenItGoes::OnlyWhenChosen,
        caution: None,
        agent: None,
        is_outside_the_home: false,
    });
}

fn leave_alone(why: &str) -> LeftAlone {
    LeftAlone::new(Path::new("/home/lena/snap/draw"), why)
}

#[test]
fn a_refusal_beats_an_offer_of_the_same_path_in_both_orders() {
    for is_offered_first in [true, false] {
        let mut findings = Findings::default();
        if is_offered_first {
            offer(&mut findings);
        }
        findings.refuse(leave_alone("it is shared"));
        offer(&mut findings);
        let leftovers = findings.finish();
        assert_eq!(leftovers.found, []);
        assert_eq!(leftovers.left_alone, [leave_alone("it is shared")]);
    }
}

#[test]
fn a_mention_gives_way_to_an_offer_and_to_a_refusal() {
    let mut findings = Findings::default();
    findings.mention(leave_alone("only its name"));
    offer(&mut findings);
    offer(&mut findings);
    let leftovers = findings.finish();
    assert_eq!(leftovers.found.len(), 1);
    assert_eq!(leftovers.left_alone, []);
    let mut findings = Findings::default();
    findings.mention(leave_alone("only its name"));
    findings.refuse(leave_alone("it is shared"));
    assert_eq!(findings.finish().left_alone, [leave_alone("it is shared")]);
}
