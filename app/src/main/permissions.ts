const ALLOWED = new Set(["fullscreen", "clipboard-sanitized-write"])

export const permissionAllowed = (permission: string) => ALLOWED.has(permission)
