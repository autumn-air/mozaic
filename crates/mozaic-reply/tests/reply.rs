use std::thread;

use anyhow::anyhow;
use mozaic_reply::{Reply, channel};

#[test]
fn a_reply_can_be_waited_on() {
    let (answer, reply) = channel("the test thread");
    thread::spawn(move || answer.send(Ok(7)));
    assert_eq!(reply.wait().unwrap(), 7);
}

#[test]
fn a_reply_can_be_awaited() {
    let (answer, reply) = channel("the test thread");
    thread::spawn(move || answer.send(Ok("seven")));
    assert_eq!(pollster::block_on(reply).unwrap(), "seven");
}

#[test]
fn an_error_answer_comes_back_as_the_error() {
    let (answer, reply) = channel::<u8>("the test thread");
    answer.send(Err(anyhow!("refused")));
    assert_eq!(reply.wait().unwrap_err().to_string(), "refused");
}

#[test]
fn an_answer_dropped_unsent_names_who_stopped() {
    let (answer, reply) = channel::<u8>("the test thread");
    drop(answer);
    assert_eq!(
        reply.wait().unwrap_err().to_string(),
        "the test thread stopped before replying"
    );
    let (answer, reply) = channel::<u8>("the test thread");
    drop(answer);
    assert_eq!(
        pollster::block_on(reply).unwrap_err().to_string(),
        "the test thread stopped before replying"
    );
}

#[test]
fn an_adapted_answer_reshapes_what_the_thread_sends() {
    let (answer, reply) = channel::<u32>("the test thread");
    let answer = answer.adapt(|all: Vec<u32>| all.last().copied().ok_or(anyhow!("none")));
    answer.send(Ok(vec![1, 2, 3]));
    assert_eq!(reply.wait().unwrap(), 3);
}

#[test]
fn a_ready_reply_holds_its_result() {
    let reply: Reply<u8> = Reply::ready(Err(anyhow!("the log is closed")));
    assert_eq!(reply.wait().unwrap_err().to_string(), "the log is closed");
}

#[test]
fn a_reply_waited_on_with_a_timeout_says_when_it_ran_out() {
    let (answer, reply) = channel::<u8>("the test thread");
    assert!(
        reply
            .wait_timeout(std::time::Duration::from_millis(20))
            .is_none()
    );
    drop(answer);
    let (answer, reply) = channel::<u8>("the test thread");
    answer.send(Ok(3));
    assert_eq!(
        reply
            .wait_timeout(std::time::Duration::from_millis(20))
            .unwrap()
            .unwrap(),
        3
    );
}
