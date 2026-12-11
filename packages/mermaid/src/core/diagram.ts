import type { ArchProject } from './project.js'
import { nativeDiagram } from '../native.js' // one line: eess's line numbers stay

export function diagram(input: string): ArchProject {
  return nativeDiagram(input)
}
