export const REDUCED_MOTION_QUERY = "(prefers-reduced-motion: reduce)"

export const scrollBehavior = (): ScrollBehavior => (matchMedia(REDUCED_MOTION_QUERY).matches ? "auto" : "smooth")
