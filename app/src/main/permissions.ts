const ALLOWED = new Set(["fullscreen", "clipboard-sanitized-write"])

const OWN = new Set(["local-fonts"])

export const permissionAllowed = (permission: string, own = false) =>
  ALLOWED.has(permission) || (own && OWN.has(permission))
