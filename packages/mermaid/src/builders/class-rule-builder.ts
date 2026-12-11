import { RuleBuilder, type RuleDescription } from '@nielspeter/eess'
import { nativeSteps } from '@nielspeter/eess/internal'
import type {
  NativeElementInfo as ElementInfo,
  NativeSelection as Selection,
} from '@nielspeter/eess/internal' // one line: eess's line numbers stay
import type { ArchProject } from '../core/project.js'
import { collectClasses, type ArchClass } from '../models/arch-class.js'
import { nativeDescribe, nativeSelect, recordBuilder, registerClassRules } from '../native.js'
import { nativeDialectBuilders } from '@nielspeter/eess/internal' // one line: eess's line numbers stay

export class ClassRuleBuilder extends RuleBuilder<ArchClass, ArchProject> {
  constructor(project: ArchProject) {
    super(project)
    recordBuilder(this, project)
  } // ADR-025 clause 2: a builder records its plan as it is made
  protected getElements(): ArchClass[] {
    return collectClasses(this.project)
  }

  // --- Predicate methods (after .that()) ---

  /**
   * After `.that()`: filter classes carrying the `<<name>>` stereotype.
   * After `.should()`: assert matched classes carry the `<<name>>` stereotype.
   */
  haveStereotype(_name: string): this {
    return this.copy()
  }

  /** Filter to classes whose name matches the pattern. */
  haveNameMatching(_pattern: RegExp): this {
    return this.copy()
  }

  /** Filter to classes whose name starts with the given prefix. */
  haveNameStartingWith(_prefix: string): this {
    return this.copy()
  }

  /** Filter to classes whose name ends with the given suffix. */
  haveNameEndingWith(_suffix: string): this {
    return this.copy()
  }

  /** Filter to classes declaring a member (field or method) with the given name. */
  haveMemberNamed(_name: string): this {
    return this.copy()
  }

  /** Filter to classes declaring a method with the given name. */
  haveMethodNamed(_name: string): this {
    return this.copy()
  }

  /** Filter to classes marked `<<abstract>>`. */
  areAbstract(): this {
    return this.copy()
  }

  /** Filter to classes declaring at least one method. */
  haveAtLeastOneMethod(): this {
    return this.copy()
  }

  /** Filter to classes with no members (empty body). */
  haveNoMembers(): this {
    return this.copy()
  }

  /**
   * Filter to classes that extend the named superclass at any depth, through inheritance or
   * realization edges (ADR-017).
   */
  extendName(_superName: string): this {
    return this.copy()
  }

  // --- Condition methods (after .should()) ---

  /** Assert matched classes have no ancestor, at any depth, carrying the `<<name>>` stereotype. */
  notExtendStereotype(_name: string): this {
    return this.copy()
  }

  /** Assert matched classes extend the named superclass at any depth (ADR-017). */
  extend(_superName: string): this {
    return this.copy()
  }

  /** Assert no class matched the preceding filters (the selection must be empty). */
  notExist(): this {
    return this.copy()
  }

  /** Assert matched classes do not carry the `<<name>>` stereotype. */
  notHaveStereotype(_name: string): this {
    return this.copy()
  }

  /** Assert matched classes depend on the named target class. */
  dependOn(_targetName: string): this {
    return this.copy()
  }

  /** Assert matched classes do not depend on the named target class. */
  notDependOn(_targetName: string): this {
    return this.copy()
  }

  /** Assert matched classes do not depend on any class carrying the `<<stereotype>>`. */
  notDependOnStereotype(_stereotype: string): this {
    return this.copy()
  }
}
nativeSteps(ClassRuleBuilder)

export function classes(project: ArchProject): ClassRuleBuilder {
  return new ClassRuleBuilder(project)
}

// ADR-025 clause 4: every rule of this builder is judged by eess-mermaid-native, and `.select()`
// is answered there (defined on the class and not configurable, so the recorder leaves it alone).
registerClassRules((b) => b instanceof ClassRuleBuilder)
nativeDialectBuilders('@nielspeter/eess-mermaid', ClassRuleBuilder) // finding 4633: never judged by the kernel as a stranger
Object.defineProperty(ClassRuleBuilder.prototype, 'select', {
  configurable: false,
  enumerable: false,
  writable: false,
  value: function select(
    this: ClassRuleBuilder,
    opts: { label: string; identify: (element: ArchClass) => ElementInfo },
  ): Selection<ArchClass> {
    return nativeSelect(this, this.project, opts)
  },
})
// `describeRule()` is the engine's, read off the recorded plan (finding 6053).
Object.defineProperty(ClassRuleBuilder.prototype, 'describeRule', {
  configurable: false,
  enumerable: false,
  writable: false,
  value: function describeRule(this: ClassRuleBuilder): RuleDescription {
    return nativeDescribe(this)
  },
})
