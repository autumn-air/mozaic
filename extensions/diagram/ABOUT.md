Keeps the diagrams your agent draws on the canvas. Ask it to draw a flow, and its shapes sit beside the terminal with no panel around them, joined by arrows with words on them. Drag a shape to move it alone, or the diagram's name to move it all; the canvas scales them with everything else.

Your agent draws one with `diagram_draw`, in the same nodes and edges as a sketch's graph, and reads it back with `diagram_read`, shapes you moved included. Drawing again under the same name changes it and keeps your shapes where you put them.
