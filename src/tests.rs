use super::*;

#[test]
fn only_marked_user_commands_match() {
    assert_eq!(command("user", true, " /goal\n修复测试 "), Some("修复测试"));
    assert_eq!(command("user", true, "/goal"), Some(""));
    assert_eq!(command("user", false, "/goal clear"), None);
    assert_eq!(command("assistant", true, "/goal pause"), None);
    assert_eq!(command("user", true, "/goals"), None);
}

#[test]
fn idle_and_control_turns_do_not_continue() {
    let mut s = None;
    assert!(before_call(&mut s, "0", None, 3).is_empty());
    for cmd in ["", "pause", "resume", "clear"] {
        assert_eq!(
            before_call(&mut s, "1", Some(cmd), 3)[0]["type"],
            "model.short_circuit"
        );
        assert!(end(&mut s, "1", None, 3).is_empty());
        assert!(s.is_none());
    }
    before_call(&mut s, "2", Some("test"), 3);
    end(&mut s, "2", None, 3);
    for cmd in ["", "pause", "clear"] {
        assert_eq!(
            before_call(&mut s, "3", Some(cmd), 3)[0]["type"],
            "model.short_circuit"
        );
        assert!(end(&mut s, "3", None, 3).is_empty());
    }
    assert!(s.is_none());
}

#[test]
fn limit_counts_working_turns_once() {
    let mut s = None;
    let actions = before_call(&mut s, "1", Some("test"), 2);
    assert_eq!(actions[0]["type"], "model.user.inject");
    assert_eq!(actions[1]["name"], DONE);
    assert_eq!(before_call(&mut s, "1", None, 2), actions);
    assert_eq!(end(&mut s, "1", None, 2)[0]["type"], "session.continue");
    assert!(end(&mut s, "1", None, 2).is_empty());
    before_call(&mut s, "2", None, 2);
    assert!(end(&mut s, "2", None, 2).is_empty());
    assert!(before_call(&mut s, "3", None, 2).is_empty());
    before_call(&mut s, "4", Some("resume"), 2);
    assert_eq!(s.as_ref().unwrap().phase, Phase::Stopped);
    assert_eq!(s.unwrap().turns, 2);
}

#[test]
fn cancellation_survives_session_restore() {
    let mut s = None;
    before_call(&mut s, "a", Some("fix"), 3);
    pause(&mut s);
    let mut restored = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert!(before_call(&mut restored, "b", None, 3).is_empty());
    assert!(end(&mut restored, "b", None, 3).is_empty());
    before_call(&mut restored, "c", Some("resume"), 3);
    assert_eq!(restored.as_ref().unwrap().turns, 2);
    assert_eq!(end(&mut restored, "c", None, 3).len(), 1);
}

#[test]
fn completion_requires_evidence_and_suppresses_continuation() {
    let mut s = None;
    before_call(&mut s, "a", Some("test"), 3);
    for input in ["bad", "{}", r#"{"evidence":" "}"#] {
        assert_eq!(finish(&mut s, "a", input)[0]["exit_code"], 1);
    }
    let input = r#"{"evidence":"cargo test passed"}"#;
    assert!(finish(&mut s, "other", input).is_empty());
    assert_eq!(finish(&mut s, "a", input)[0]["exit_code"], 0);
    assert!(before_call(&mut s, "a", None, 3).is_empty());
    assert!(end(&mut s, "a", None, 3).is_empty());
    assert!(status(s.as_ref(), 3).contains("cargo test passed"));
}

#[test]
fn progress_is_bounded_and_replacing_the_goal_resets_it() {
    let mut s = None;
    before_call(&mut s, "a", Some("first"), 2);
    end(&mut s, "a", Some(&"測".repeat(600)), 2);
    let summary = status(s.as_ref(), 2);
    assert!(summary.ends_with(&"測".repeat(512)));
    assert!(!summary.contains(&"測".repeat(513)));
    before_call(&mut s, "b", Some("second"), 2);
    assert!(!status(s.as_ref(), 2).contains("測"));
    assert_eq!(s.unwrap().turns, 1);
}
