// The declarations of `ts-morph-shape.mjs`, for the test that compares its answer with the shape file.
export interface TsMorphShape {
  protos: string[]
  kinds: Record<string, string>
  classes: Record<string, string>
  node: string
  objects: Record<string, string>
  properties: string
}
export function shapeOf(tsMorph: object): TsMorphShape
export function shapeFile(shape: TsMorphShape, version: string): string
