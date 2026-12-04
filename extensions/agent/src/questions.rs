use crate::mozaic_agent::QuestionReply;

pub fn said(reply: &QuestionReply) -> String {
    let other = reply.other.iter().map(|other| format!("“{other}”"));
    let said: Vec<String> = reply.picked.iter().cloned().chain(other).collect();
    said.join(", ")
}

pub fn turn_of(question: &str) -> Option<u32> {
    question.split('-').next()?.parse().ok()
}
