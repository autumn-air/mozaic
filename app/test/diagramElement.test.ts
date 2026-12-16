// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { elementAt, elementSelection, elementTitle } from "../src/renderer/diagramElement.ts"

const graph = {
  nodes: [
    { id: "auth", label: "Auth service" },
    { id: "db", label: "DB" },
    { id: "gw", label: "Gateway" },
    { id: "lonely", label: "Lonely" },
  ],
  edges: [
    { from: "auth", to: "db", label: "reads" },
    { from: "gw", to: "auth" },
  ],
}

describe("which diagram element was right-clicked", () => {
  it("reads a shape from its data-node", () => {
    document.body.innerHTML = `<figure><div class="graph-node" data-node="auth"><span id="in">Auth</span></div></figure>`
    expect(elementAt(document.getElementById("in"))).toEqual({ node: "auth" })
  })

  it("reads an arrow from its ends", () => {
    document.body.innerHTML = `<figure><path id="line" class="graph-edge-hit" data-from="auth" data-to="db"></path></figure>`
    expect(elementAt(document.getElementById("line"))).toEqual({ from: "auth", to: "db" })
  })

  it("finds nothing in empty space", () => {
    document.body.innerHTML = `<figure id="space"></figure>`
    expect(elementAt(document.getElementById("space"))).toBeNull()
    expect(elementAt(null)).toBeNull()
  })
})

describe("naming a diagram element for the agent", () => {
  it("names a shape with its id and what it connects to", () => {
    expect(elementTitle(graph, "Flow", { node: "auth" })).toBe(
      'the diagram "Flow", the shape "Auth service" (id auth; connects to "DB", "Gateway")',
    )
  })

  it("names a shape with no arrows by its id alone", () => {
    expect(elementTitle(graph, "Flow", { node: "lonely" })).toBe('the diagram "Flow", the shape "Lonely" (id lonely)')
  })

  it("names an arrow by the two labels it joins and its words", () => {
    expect(elementTitle(graph, "Flow", { from: "auth", to: "db" })).toBe(
      'the diagram "Flow", the arrow "reads" from "Auth service" to "DB" (ids auth → db)',
    )
    expect(elementTitle(graph, "Flow", { from: "gw", to: "auth" })).toBe(
      'the diagram "Flow", the arrow from "Gateway" to "Auth service" (ids gw → auth)',
    )
  })

  it("is nothing for an element the diagram no longer has", () => {
    expect(elementTitle(graph, "Flow", { node: "gone" })).toBeNull()
    expect(elementTitle(graph, "Flow", { from: "auth", to: "gw" })).toBeNull()
  })

  it("makes a selection of the panel that names the element and no text", () => {
    const selection = elementSelection("panel:1", "mozaic:diagram", graph, "Flow", { node: "db" })
    expect(selection).toMatchObject({
      panel: "panel:1",
      about: "mozaic:diagram",
      text: "",
      entry: null,
      path: null,
      title: 'the diagram "Flow", the shape "DB" (id db; connects to "Auth service")',
    })
  })
})
