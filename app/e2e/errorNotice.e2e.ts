import { test } from "@playwright/test"
import { errorNotice, failedRowAction, failedUnfold } from "./errorNotice.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Error notice: a failed button shows a box next to it with a plain line and Details, Copy works, the Inbox keeps a line, and Try again clears both", async () => {
  const you = profile("error-notice")
  try {
    await inWindow(you, (page) => errorNotice(page, you, process.env.ERROR_SHOTS))
  } finally {
    removed(you)
  }
})

test("Error notice: a row that can't unfold shows the compact notice under it, with Try again", async () => {
  const you = profile("error-unfold")
  try {
    await inWindow(you, (page) => failedUnfold(page, you, process.env.ERROR_SHOTS))
  } finally {
    removed(you)
  }
})

test("Error notice: a failed row action shows its notice right under that row, and Try again clears it", async () => {
  const you = profile("error-row")
  try {
    await inWindow(you, (page) => failedRowAction(page, you, process.env.ERROR_SHOTS))
  } finally {
    removed(you)
  }
})
