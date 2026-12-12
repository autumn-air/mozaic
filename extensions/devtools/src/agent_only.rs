use crate::mozaic_devtools::Problem;

const DESIGN_TAG: &str = " (design)";

pub fn for_the_agent_only(problem: &Problem) -> bool {
    problem.message.ends_with(DESIGN_TAG)
}
