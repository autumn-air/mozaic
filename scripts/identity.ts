import { settleFolders } from "../app/src/main/identityFiles.ts"

if (process.argv[2] !== "name") {
  console.error("usage: bun scripts/identity.ts name")
  process.exit(2)
}
console.log(settleFolders(process.env, false).name)
