export const REVIEW_COMMAND = "/review-pr"

const COMMENTS = /<!--[\s\S]*?-->/g
const HEADING = /^#{1,6}\s+(.*?)\s*#*\s*$/
const REVIEW_TITLE = /^review$/i
const REVIEWED = /^\s*(?:[-*]\s+)?\**Reviewed:\**\s*`?([0-9a-f]{40})`?\s*$/i

const reviewSections = (body: string): readonly (readonly string[])[] => {
  const sections: string[][] = []
  let current: string[] | null = null
  for (const line of body.replace(COMMENTS, "").split(/\r?\n/)) {
    const title = HEADING.exec(line)?.[1]
    if (title !== undefined) {
      current = REVIEW_TITLE.test(title) ? [] : null
      if (current) sections.push(current)
    } else current?.push(line)
  }
  return sections
}

export const reviewedCommits = (body: string): readonly string[] =>
  reviewSections(body)
    .flat()
    .flatMap((line) => REVIEWED.exec(line)?.[1]?.toLowerCase() ?? [])

export const reviewProblem = (body: string, headSha: string): string | null => {
  const head = headSha.trim().toLowerCase()
  const rerun = `Run ${REVIEW_COMMAND} in your Claude, paste the section it writes under "## Review" in the pull request's description, and edit the description to save it.`
  if (reviewSections(body).length === 0) return `The pull request description has no "## Review" section. ${rerun}`
  const reviewed = reviewedCommits(body)
  if (reviewed.length === 0) return `The "## Review" section has no "Reviewed: <full commit sha>" line. ${rerun}`
  if (!reviewed.includes(head))
    return `The review is for ${reviewed.map((sha) => sha.slice(0, 7)).join(", ")}, but the pull request's latest commit is ${head.slice(0, 7)}. A push after the review means running it again. ${rerun}`
  return null
}
