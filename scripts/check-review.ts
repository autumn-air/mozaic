import { reviewProblem } from "./reviewPlan.ts"

const headSha = process.env.HEAD_SHA ?? ""
const body = process.env.PR_BODY ?? ""

if (!/^[0-9a-f]{40}$/i.test(headSha)) {
  console.error("HEAD_SHA must be the pull request's full head commit sha.")
  process.exit(2)
}

const problem = reviewProblem(body, headSha)
if (problem) {
  console.error(problem)
  process.exit(1)
}
console.log(`The review names the latest commit, ${headSha}.`)
