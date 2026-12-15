"""The sabotage matrix of eess-py's scopes, names, resolution and rules (plan 0686, tasks 17 to 19,
24 to 27 and 30 to 37; spikes 0693 and 0695).

Each row breaks one rule of `src/scopes.rs`, `src/scopes/names.rs`, `src/resolve.rs`, `src/plan.rs`,
`src/project.rs`, `src/judge.rs`, `src/hints.rs`, `src/facts.rs`, `src/globs.rs`, `src/names.rs`,
`src/imports.rs` or `src/targets.rs`, or of the kernel's walk, rule reader and terminal where eess-py is the first to use them, by one text
replacement, and the crate's unit tests, its facts, resolution and rule cases
(`tests/facts_cases.rs`, `tests/resolve_cases.rs`, `tests/resolve_limits.rs`, `tests/rule_cases.rs`)
or the kernel's `file_walk`, `recorded_rule` and `terminal` tests must go red under it: a row that
stays green names a rule no recorded case holds. It runs in a copy of the native tree, never the checkout, so a run stopped
half way leaves nothing broken.

    python3 -I native/crates/eess-py-native/tests/sabotage.py [--target <dir>] [row substring]

The copy builds in a target folder of its own (`--target`, `native/target/sabotage` by default),
never the checkout's: Cargo shares a build between two copies of one workspace, and a sabotaged
build left in the checkout's folder would be taken for the checkout's own. Two to
six seconds a row once the first build is done (a few minutes cold): about a quarter of an hour for
every row.
`cargo` must be on the PATH.
"""

import argparse
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

NATIVE = pathlib.Path(__file__).resolve().parents[3]
CRATE = "crates/eess-py-native"
SCOPES = f"{CRATE}/src/scopes.rs"
NAMES = f"{CRATE}/src/scopes/names.rs"
RESOLVE = f"{CRATE}/src/resolve.rs"
PLAN = f"{CRATE}/src/plan.rs"
PROJECT = f"{CRATE}/src/project.rs"
JUDGE = f"{CRATE}/src/judge.rs"
HINTS = f"{CRATE}/src/hints.rs"
FACTS = f"{CRATE}/src/facts.rs"
GLOBS = f"{CRATE}/src/globs.rs"
NAMED = f"{CRATE}/src/names.rs"
IMPORTS = f"{CRATE}/src/imports.rs"
TARGETS = f"{CRATE}/src/targets.rs"
TERMINAL = "crates/eess-kernel-native/src/terminal.rs"
WALK = "crates/eess-kernel-native/src/file_walk.rs"
READER = "crates/eess-kernel-native/src/recorded_rule.rs"

# (what the row breaks, file, the text, its replacement)
ROWS = [
    # The comprehensions CPython inlines (`inline_comprehension`).
    ("a merge overwrites the scope's entry", SCOPES, "        match uses.get(name) {\n            None => {", "        match None::<&Use> {\n            None => {"),
    ("no comprehension inlined", SCOPES, "let inline = child.block == Block::Comprehension && !can_see_class;", "let inline = false;"),
    ("a comprehension inlined where a class is seen", SCOPES, "let inline = child.block == Block::Comprehension && !can_see_class;", "let inline = child.block == Block::Comprehension;"),
    ("a merged free name stays free", SCOPES, "    if !free_in_child {\n        comprehension_free.remove(name);", "    if false {\n        comprehension_free.remove(name);"),
    ("a child's free names ignored", SCOPES, "        .any(|child| child.resolved.get(name) == Some(&Resolved::Free));", "        .any(|_| false);"),
    ("a class settles free names", SCOPES, "                if existing.binds() && !class {", "                if existing.binds() {"),
    ("no inlined cells", SCOPES, "            inlined_cells.insert(name.clone());", ""),
    ("a class comprehension keeps `__class__`", SCOPES, "    if remove_class {\n", "    if false {\n"),
    ("a generator expression inlined", SCOPES, "        let block = if generator {\n            Block::Function", "        let block = if false {\n            Block::Function"),
    # `analyze_block` and `analyze_name`.
    ("no cells", SCOPES, "                *scope = Resolved::Cell;", ""),
    ("nothing passes through", SCOPES, "        if node.uses.contains_key(name) || bound.as_ref().is_some_and(|b| !b.contains(name)) {", "        if true {"),
    ("no `__class__` for methods", SCOPES, "        new_bound.insert(\"__class__\".to_owned());", ""),
    ("`global` keeps the name bound", SCOPES, "            bound.remove(name);", ""),
    ("a class's names not seen", SCOPES, "        if class.binds() && !class.nonlocal {\n            return Resolved::GlobalImplicit;", "        if false {\n            return Resolved::GlobalImplicit;"),
    ("a class's `nonlocal` seen as its binding", SCOPES, "        if class.binds() && !class.nonlocal {", "        if class.binds() {"),
    ("a class's `global` not seen", SCOPES, "        if class.declared_global {\n            return Resolved::GlobalExplicit;", "        if false {\n            return Resolved::GlobalExplicit;"),
    # The compiler's own scopes.
    ("type parameters in a class see no class", SCOPES, "        node.can_see_class = self.current.block == Block::Class;\n        self.enter(node, |walk| {", "        node.can_see_class = false;\n        self.enter(node, |walk| {"),
    ("bounds read in the type-parameter scope", SCOPES, "walk.hidden(param.name().id.as_str(), false, |walk| {", "(|walk: &mut Self| {"),
    ("future annotations read on 3.14 on", SCOPES, "            if walk.future_annotations {", "            if walk.future_annotations && walk.reads_annotations() {"),
    ("future annotations read on every version", SCOPES, "            if walk.future_annotations {", "            if false {"),
    ("a future import after a docstring not read", SCOPES, "        && first.value.is_string_literal_expr()", "        && false"),
    ("a complex target's annotation evaluated", SCOPES, "&& (assign.simple || self.reads_annotations());", ";"),
    ("a bare generator placed at its element", SCOPES, ".get(&(expr.start(), expr.end()))", ".get(&(expr.end(), expr.start()))"),
    ("a bare generator keyed by its start alone", SCOPES, ".insert((generator.start(), generator.end()), call.arguments.start());", ".insert((generator.start(), generator.start()), call.arguments.start());"),
    ("a try's parts in the tree's order on 3.12", SCOPES, "            Stmt::Try(stmt) if self.version == PyVersion::Py312 => {", "            Stmt::Try(stmt) if false => {"),
    ("a try's parts in 3.12's order on every version", SCOPES, "            Stmt::Try(stmt) if self.version == PyVersion::Py312 => {", "            Stmt::Try(stmt) => {"),
    ("an annotation scope for each annotation", SCOPES, "            } else if !walk.reads_annotations() && shared {", "            } else if false {"),
    ("a scope for a lambda no table holds", SCOPES, "                if self.no_scopes =>", "                if false =>"),
    ("no scope dropped for a lambda in what no table holds", SCOPES, "            Expr::Lambda(_)\n            | Expr::Generator(_)", "            Expr::Generator(_)"),
    ("no scope dropped for a generator there", SCOPES, "            | Expr::Generator(_)\n", ""),
    ("no scope dropped for a list comprehension there", SCOPES, "            | Expr::ListComp(_)\n", ""),
    ("no scope dropped for a set comprehension there", SCOPES, "            | Expr::SetComp(_)\n", ""),
    ("no scope dropped for a dict comprehension there", SCOPES, "            | Expr::DictComp(_)\n", ""),
    ("a parenthesized generator at the call's parenthesis", SCOPES, "                        && !generator.parenthesized", "                        && true"),
    ("a function's annotations shared with the scope around", SCOPES, "self.read_annotations(&all, in_class, evaluated, false)", "self.read_annotations(&all, in_class, evaluated, true)"),
    ("3.12's `finally` not walked", SCOPES, "                self.visit_body(&stmt.finalbody);\n            }\n            _ => visitor", "            }\n            _ => visitor"),
    ("a scope's names quiet inside a quiet annotation", SCOPES, "        let quiet = std::mem::replace(&mut self.quiet, false);", "        let quiet = self.quiet;"),
    ("a function body's annotation names entered", SCOPES, "                walk.quiet = true;\n", ""),
    ("`__debug__` looked up", SCOPES, "evaluated: self.evaluated && id != \"__debug__\",", "evaluated: self.evaluated,"),
    # The walrus (`symtable_extend_namedexpr_scope`).
    ("a walrus binds in its comprehension", SCOPES, "            Some(scope) if scope.block == Block::Function => {", "            Some(scope) if false => {"),
    ("a module walrus binds in its comprehension", SCOPES, "            Some(scope) if scope.block == Block::Module => {", "            Some(scope) if false => {"),
    ("a walrus binds in the innermost scope around", SCOPES, "            .find(|scope| !scope.comprehension())", "            .find(|_| true)"),
    # Imports bound in another scope.
    ("an import under `global` is the function's", SCOPES, "        if declared.declared_global && !module_level {", "        if false {"),
    ("an import under `nonlocal` is the function's", SCOPES, "            .then(|| self.nonlocal_binder(bound))", "            .then(|| None::<&mut Node>)"),
    # Private names.
    ("nothing mangled", SCOPES, "        if private && listed && !stripped.is_empty() {", "        if false {"),
    ("a class named `__` mangles", SCOPES, "        if private && listed && !stripped.is_empty() {", "        if private && listed {"),
    ("a generic class mangles every name", SCOPES, "            .is_none_or(|only| only.contains(name));", "            .is_none_or(|_| true);"),
    ("a class's bases mangled with its own name", SCOPES, "            self.private.clone_from(&outer);", ""),
    ("the private name kept after the class", SCOPES, "        self.private = outer;\n", ""),
    ("an import's name not mangled", SCOPES, "        let bound = self.mangle(bound);\n", "        let bound = bound.to_owned();\n"),
    ("a `global` name not mangled", SCOPES, "                    let name = self.mangle(name.id.as_str());", "                    let name = name.id.to_string();"),
    # The compiler's lookups (`nameop`, `TweakInlinedComprehensionScopes`).
    ("no class-block override", NAMES, "            if differs || in_class_block {", "            if differs {"),
    ("no cell-over-free exception", NAMES, "                && !(inner == Resolved::Cell && scope == Some(Resolved::Free));", ";"),
    ("no hidden fast local", NAMES, "                fast_hidden |= !unit.function_like();", ""),
    ("a walrus target owned by its comprehension", NAMES, "            if used.assigned && !used.nonlocal {", "            if used.assigned {"),
    ("a comprehension owns nothing", NAMES, "                owner = unit_at + 1 + step;", ""),
    ("a class comprehension reads by name", NAMES, "            if unit.block == Block::Class && in_inlined {\n                Lookup::Global", "            if false {\n                Lookup::Global"),
    ("an annotation scope sees no class (closure)", NAMES, "                if (unit.block == Block::Class && !in_inlined) || unit.can_see_class =>", "                if unit.block == Block::Class && !in_inlined =>"),
    ("an annotation scope sees no class (global)", NAMES, "            Some(Resolved::GlobalImplicit) if unit.function_like() && unit.can_see_class => {", "            Some(Resolved::GlobalImplicit) if false => {"),
    ("a never-evaluated local read from the module", NAMES, "                Some(Resolved::Local | Resolved::Cell) => Some(visible),", "                Some(Resolved::Local | Resolved::Cell) => Some(0),"),
    ("an unevaluated name read as evaluated", NAMES, "        if !occurrence.evaluated {", "        if false {"),
    # The binding a lookup reads (spike 0693).
    ("a closure may read a class", NAMES, "            scope.block != Block::Class\n                && matches!(", "            true\n                && matches!("),
    ("a compiler cell read as the module's", NAMES, "        let Some(binder) = binder else {\n            return (Origin::Local, Vec::new());", "        let Some(binder) = binder.or(Some(0)) else {\n            return (Origin::Local, Vec::new());"),
    ("no fallback for a class's global lookup", NAMES, "|class| (Some(class), Some(0))", "|class| (Some(class), None)"),
    ("no fallback for a class's closure lookup", NAMES, "|class| (Some(class), free)", "|class| (Some(class), None)"),
    ("a class's fallback reads only an import", NAMES, "                fallen => fallen,", "                fallen @ (Origin::Import(_), _) => fallen,\n                _ => (Origin::Local, Vec::new()),"),
    ("a rebinding read as a local", NAMES, "            [] if node.uses.get(name).is_some_and(|used| used.binds()) => Origin::Local,", "            _ if node.uses.get(name).is_some_and(|used| used.assigned) => Origin::Local,\n            [] if node.uses.get(name).is_some_and(|used| used.binds()) => Origin::Local,"),
    ("a `*` import read as no binding", NAMES, "            [] if module.star => Origin::Declined(\"star-import\"),", ""),
    # Resolution (tasks 24 to 27): importlib's finders over the host's data.
    ("no built-in importer", RESOLVE, "if !name.contains('.') && self.environment.builtin_module_names.contains(name) {", "if false {"),
    ("no frozen importer", RESOLVE, "        if let Some(frozen) = self.frozen(name) {", "        if let Some(frozen) = self.frozen(name).filter(|_| false) {"),
    ("no standard library by name", RESOLVE, "            Found::NotFound if stdlib() => Found::Stdlib,", "            Found::NotFound if false => Found::Stdlib,"),
    ("the standard library by name under a root", RESOLVE, "                && !self.in_roots(&self.find_by_finders(top))\n        };", "        };"),
    ("sys.path before the roots", RESOLVE, "                self.search(name, roots.chain(path))", "                self.search(name, path.chain(roots))"),
    ("every root its first", RESOLVE, ".map(|(at, root)| (root.path.as_path(), Some(Entry::Root(at))));", ".map(|(_, root)| (root.path.as_path(), Some(Entry::Root(0))));"),
    ("every path entry its first", RESOLVE, ".map(|(at, path)| (path.as_path(), Some(Entry::Path(at))));", ".map(|(_, path)| (path.as_path(), Some(Entry::Path(0))));"),
    ("a module before a package", RESOLVE, "                if let Some(init) = init {", "                if let Some(init) = init.filter(|_| false) {"),
    ("a folder before a module beside it", RESOLVE, "                .find(|file| listing.files.contains(file));", "                .find(|file| listing.files.contains(file) && !is_folder);"),
    ("an early namespace folder wins", RESOLVE, "            if is_folder {\n                portions.push(package);", "            if is_folder {\n                return Found::Namespace { portions: vec![package] };"),
    ("no namespace package", RESOLVE, "        if portions.is_empty() {", "        if true {"),
    ("compiled code before source", RESOLVE, '            .chain([".py", ".pyc"])', '            .chain([".pyc", ".py"])'),
    ("no extension modules", RESOLVE, "            .map(String::as_str)\n            .chain(", "            .map(String::as_str)\n            .filter(|_| false)\n            .chain("),
    ("extension modules after source", RESOLVE, "        self.environment\n            .extension_suffixes\n            .iter()\n            .map(String::as_str)\n            .chain([\".py\", \".pyc\"])", "        [\".py\"]\n            .into_iter()\n            .chain(self.environment.extension_suffixes.iter().map(String::as_str))\n            .chain([\".pyc\"])"),
    ("a link not followed", RESOLVE, "        match std::fs::metadata(entry.path()) {", "        match std::fs::symlink_metadata(entry.path()) {"),
    ("a module's own name its package", RESOLVE, "            parts.pop();\n        }\n        for _ in 1..level {", "        }\n        for _ in 1..level {"),
    ("one level too few", RESOLVE, "        for _ in 1..level {", "        for _ in 2..level {"),
    ("a submodule only a file", RESOLVE, "                Found::File { .. }\n                    | Found::Namespace { .. }\n                    | Found::Frozen\n", "                Found::File { .. }\n"),
    ("a frozen submodule unread", RESOLVE, "            let found = match self.frozen(&full) {", "            let found = match None {"),
    ("a frozen name a submodule of a module", RESOLVE, "                Some(frozen) if frozen_package || locations(&found).is_some() => frozen,", "                Some(frozen) => frozen,"),
    ("a frozen submodule only of a frozen package", RESOLVE, "                Some(frozen) if frozen_package || locations(&found).is_some() => frozen,", "                Some(frozen) if frozen_package => frozen,"),
    ("a relative from-import names its module", RESOLVE, '(ImportKind::From, Some(name)) => format!("{module}.{name}"),', '(ImportKind::From, Some(_)) => module.to_owned(),'),
    ("two relative origins not declined", RESOLVE, '            _ => resolution.declined = Some("imported-twice"),', '            _ => {}'),
    ("no project origin", RESOLVE, "                Some(if self.in_roots(&self.find_by_finders(top)) {", "                Some(if false {"),
    ("no standard-library origin on the path", RESOLVE, "                } else if self.environment.stdlib_module_names.contains(top) {", "                } else if false {"),
    # Declines (task 27): what the host's data cannot answer, by name.
    ("`__main__` looked for", RESOLVE, '        if top == "__main__" {', '        if false {'),
    ("another finder ignored", RESOLVE, "            Found::NotFound if !environment.meta_path_finders.is_empty() => Found::Declined {", "            Found::NotFound if false => Found::Declined {"),
    ("a `.pth` import ignored", RESOLVE, "            Found::NotFound if !environment.pth_import_lines.is_empty() => Found::Declined {", "            Found::NotFound if false => Found::Declined {"),
    ("a path-assigning package searched", RESOLVE, "        if searched != Found::NotFound || !self.assigns_path_at(path) {", "        if true {"),
    ("a declined submodule dropped", RESOLVE, "                    | Found::Declined { .. }\n", "\n"),
    ("a namespace declared unseen", RESOLVE, 'source.contains("__path__") || source.contains("declare_namespace")', 'source.contains("__path__")'),
    ("`__import__` not a dynamic import", RESOLVE, 'Some("importlib.import_module" | "__import__" | "builtins.__import__")', 'Some("importlib.import_module" | "builtins.__import__")'),
    ("`builtins.__import__` not a dynamic import", RESOLVE, 'Some("importlib.import_module" | "__import__" | "builtins.__import__")', 'Some("importlib.import_module" | "__import__")'),
    # The rules (tasks 30 to 32): the rule cases must see each.
    ("rule: misplaced filters ignored", PLAN, "                    misplaced.push(s.describe())", "                    drop(s)"),
    ("rule: hidden folders walked", PROJECT, "    } else if name.starts_with('.') {", "    } else if name.starts_with('.') && false {"),
    ("rule: a step points at the wrong task", PLAN, 'pending: &[("modules", 38)],', 'pending: &[("modules", 37)],'),
    ("rule: the package rule dropped", PROJECT, 'if folder.join("__init__.py").is_file() || folder.join("__init__.pyi").is_file() {', "if false {"),
    ("rule: a stub package not a package", PROJECT, 'if folder.join("__init__.py").is_file() || folder.join("__init__.pyi").is_file() {', 'if folder.join("__init__.py").is_file() {'),
    ("rule: a folder the rule names left out by its marker", PROJECT, "        if self.is_named(relative) || self.on_the_way(relative) {\n            return None;\n        }\n        let own", "        if false {\n            return None;\n        }\n        let own"),
    ("rule: what lies beside the way walked", PROJECT, "        if let Some((ancestor, marker)) = named.beside_the_way(&root_path, &path) {", "        if let Some((ancestor, marker)) = named.beside_the_way(&root_path, &path).filter(|_| false) {"),
    ("rule: a named folder behind a link judged", PROJECT, "            if let Some((path, _)) = blocked {", "            if let Some((path, _)) = blocked.filter(|_| false) {"),
    ("rule: a link to a package read as a folder", PROJECT, '    let what = if link.join("__init__.py").is_file() || link.join("__init__.pyi").is_file() {', "    let what = if false {"),
    ("rule: a link whose target is walked disclosed as left out", PROJECT, "    if left_out {\n        LeftOut {", "    if true {\n        LeftOut {"),
    ("rule: a left-out count passes links over", PROJECT, 'walk_marked("", &dir, &root, &|_, _| None).files;', 'eess_kernel::file_walk::walk_files("", &dir, &root, &|_| false);'),
    ("rule: doNotResideIn read as resideIn", JUDGE, '                    inside: step.name == "resideIn",', "                    inside: true,"),
    ("rule: sourceEmpty never set", JUDGE, "            source_empty: project.source_empty(),", "            source_empty: false,"),
    ("rule: a step's arguments read as a glob", PLAN, "    let args = read_args(name, def.args, args)?;", "    let args = read_args(name, Args::Glob, args)?;"),
    ("rule: a refusal names its path from the project's root", PROJECT, '    if root == "." || root.is_empty() {\n        return path.to_owned();', '    if true {\n        return path.to_owned();'),
    ("rule: an ignore glob reads a hidden name", PROJECT, "        .map(|g| Glob::new(g, false).map(|glob| (g.clone(), glob)))", "        .map(|g| Glob::new(g, true).map(|glob| (g.clone(), glob)))"),
    ("rule: a passed-through count stays at one", PROJECT, "                Some(LeftOut { files: Some(n), .. }) => *n += 1,\n                _ => passed.push", "                Some(LeftOut { files: Some(_), .. }) => {}\n                _ => passed.push"),
    ("rule: only the nearest folder beside the way", PROJECT, "            at = ancestor;\n        }\n        None", "            at = ancestor;\n            break;\n        }\n        None"),
    ("rule: a scriptDirs entry outside the root walked", PROJECT, "            if !path.starts_with(&root) {\n                return Err(format!(\n                    \"project({{ scriptDirs }}) names `{dir}`, outside", "            if false {\n                return Err(format!(\n                    \"project({{ scriptDirs }}) names `{dir}`, outside"),
    ("rule: a missing scriptDirs entry read as a root", PROJECT, "            if !path.is_dir() {\n                return Err(format!(\n                    \"project({{ scriptDirs }})", "            if false {\n                return Err(format!(\n                    \"project({{ scriptDirs }})"),
    ("rule: a root by another path read as outside", PROJECT, "            if under_by_another_path {", "            if false {"),
    # The kernel's walk and reader, which eess-py is the first to use (their own unit tests hold them).
    ("walk: a folder it cannot read passed over", WALK, "                .push((from_root(dir), NotWalked::Unreadable(error.to_string())));", "                .push((from_root(dir), NotWalked::BrokenLink));"),
    ("walk: a folder left out walked", WALK, "            match leave_out(&std::path::Path::new(cwd).join(&path), &relative) {", "            match None::<String> {"),
    ("walk: a link to a folder followed", WALK, "                Ok(target) if target.is_dir() => {\n                    walked\n                        .not_walked\n                        .push((from_root(&path), NotWalked::FolderLink));\n                }", "                Ok(target) if target.is_dir() => walk_marked_into(cwd, &path, root, leave_out, walked),"),
    ("reader: .should() takes no reason from rule()", READER, "                if let Some(Some(because)) = &metadata_because {", "                if let Some(Some(because)) = &None::<Option<String>> {"),
    ("reader: null read as absent", READER, "        if let Some(Value::Null) = args.iter().find(|a| a.is_null()) {", "        if let Some(Value::Null) = None::<&Value> {"),
    # `functions()` and its type hints (task 33).
    ("hints: a condition before .should() counted", PLAN, "    conditions_assert(&steps)?;\n", ""),
    ("hints: a condition after a second .that() counted", PLAN, "            RuleStep::That => asserting = false,\n            RuleStep::Dialect(step) if step.kind == Kind::Condition", "            RuleStep::That => {}\n            RuleStep::Dialect(step) if step.kind == Kind::Condition"),
    ("hints: the receiver asked for a hint", HINTS, "        .skip(usize::from(has_receiver(def, facts)))\n", ""),
    ("hints: a static method has a receiver", HINTS, "\n        && !is_static(def, facts)", ""),
    ("hints: a staticmethod of the project's own read as the builtin", HINTS, "read.resolved.declined.is_some()", "true"),
    ("hints: a staticmethod a `*` import may rebind passed over", HINTS, "read.resolved.declined.is_some()", "false"),
    ("hints: `*args` read as the receiver", HINTS, "matches!(p.kind, ParamKind::PositionalOnly | ParamKind::Positional)", "p.name != \"\""),
    ("hints: a nested function has a receiver", HINTS, "    def.in_class\n        && params", "    params"),
    ("hints: the return not asked for", HINTS, "            annotation: returns.as_deref(),", "            annotation: returns.as_deref().or(Some(\"\")),"),
    ("hints: a receiver's hint passed over", HINTS, "    let hinted: Vec<&Place<'_>> = places\n        .iter()", "    let hinted: Vec<&Place<'_>> = places\n        .iter()\n        .skip(1)"),
    ("hints: a class read as a function", JUDGE, "                    .filter(|def| matches!(def.kind, DefKind::Function { .. }))\n", ""),
    ("hints: a finding on the `def`, not the first decorator", JUDGE, "def.first_line, message, fix);", "def.line, message, fix);"),
    # The four options of `haveTypeHints()` (task 34).
    ("options: one the step does not read passed over", PLAN, "        .find(|key| !defs.iter().any(|d| d.name == *key))", "        .find(|_| false)"),
    ("options: any value taken for a flag", PLAN, "(OptionKind::Flag, Some(value @ Value::Bool(true)))", "(OptionKind::Flag, Some(value))"),
    ("options: a false flag read as given", PLAN, "            (_, None) | (OptionKind::Flag, Some(Value::Bool(false))) => {}\n            (OptionKind::Flag, Some(value @ Value::Bool(true)))", "            (_, None) => {}\n            (OptionKind::Flag, Some(value @ Value::Bool(_)))"),
    ("options: not in the rule's sentence", PLAN, "            PyArgs::Options(given) if !given.is_empty() => {", "            PyArgs::Options(given) if given.len() > 9 => {"),
    ("options: ignoreStarArgs not read", HINTS, 'step.flag("ignoreStarArgs")', "false"),
    ("options: ignoreStarArgs ignores every parameter", HINTS, "place.star && step.flag", "step.flag"),
    ("options: ignoreInitReturn not read", HINTS, 'is_init && step.flag("ignoreInitReturn")', "false"),
    ("options: ignoreInitReturn for a function outside a class", HINTS, 'def.in_class && def.name == "__init__"', 'def.name == "__init__"'),
    ("options: refuseAny not read", HINTS, 'step.flag("refuseAny")', "false"),
    ("options: an alias of Any taken for a hint", HINTS, 'Some(import) => import.name.as_deref() == Some("Any"),', 'Some(import) => import.name.as_deref() == Some("Any") && import.asname.is_none(),'),
    ("options: a name imported as another read as Any", HINTS, 'Some(import) => import.name.as_deref() == Some("Any"),', "Some(_) => true,"),
    ("options: a quoted Any taken for a hint", HINTS, "unquoted(annotation.trim())", "annotation.trim()"),
    ("options: `typing.Any` taken for a hint", HINTS, "        return path.split('.').all(crate::resolve::is_name);", "        return path.is_empty();"),
    ("options: an attribute of a call read as Any", HINTS, "        return path.split('.').all(crate::resolve::is_name);", "        return !path.is_empty();"),
    ("options: the module's own Any refused", HINTS, '                && !facts.defs.iter().any(|def| def.qualname == "Any")\n', ""),
    ("options: the module's own assigned Any refused", HINTS, '                && !facts.variables.iter().any(|v| v.qualname == "Any")\n', ""),
    ("options: the module's own aliased Any refused", HINTS, '                && !facts.type_aliases.iter().any(|alias| alias.name == "Any")', ""),
    ("options: publicOnly not read", HINTS, 'step.flag("publicOnly")', "false"),
    ("options: a dunder read as private", HINTS, "(dunder || !name.starts_with('_'))", "(!dunder && !name.starts_with('_'))"),
    ("options: a nested function read as public", HINTS, '        name != "<locals>" && (', "        ("),
    ("options: an element no condition judges counted as examined", JUDGE, "judged.into_iter().filter(|judged| *judged).count()", "judged.len()"),
    # The filters (task 35).
    ("filters: arePublic holds of every element", JUDGE, '("arePublic", _) => Box::new(Is(is_public)),', '("arePublic", _) => Box::new(Is(|_| true)),'),
    ("filters: a variable never public", JUDGE, "        What::Variable(variable) => hints::is_public(&variable.qualname),", "        What::Variable(_) => false,"),
    ("filters: areMethods holds of every function", JUDGE, "matches!(what, What::Function(def, _) if def.in_class)", "matches!(what, What::Function(..))"),
    ("filters: areAsync holds of every function", JUDGE, "is_async: true, ..", ".."),
    ("filters: areClassFields holds of every variable", JUDGE, "matches!(what, What::Variable(variable) if variable.in_class)", "matches!(what, What::Variable(_))"),
    ("filters: only the first name asked for", JUDGE, "names_one_of(self.names)", "names_one_of(&self.names[..1])"),
    ("filters: the first decorator decides", JUDGE, "                Names::No => {}\n                Names::Open(why) => open", "                Names::No => return Names::No,\n                Names::Open(why) => open"),
    ("filters: a decorator that names nothing passed over", JUDGE, 'None => Names::Open(format!("`@{written}` is no name")),', "None => Names::No,"),
    ("filters: an undecided decorator passed over", JUDGE, "open.map_or(Names::No, Names::Open)", "Names::No"),
    ("filters: `builtins.x` another name than `x`", NAMED, 'name.strip_prefix("builtins.").unwrap_or(name).to_owned()', "name.to_owned()"),
    ("filters: a decorator the module defines only as written", NAMED, "            names: module\n                .map(|module| format!(\"{module}.{written}\"))\n                .into_iter()\n                .chain([written])\n                .collect(),", "            names: BTreeSet::from([written]),"),
    ("filters: a `*` import's names taken as certain", NAMED, 'open: Some(format!("a `*` import may bind `{written}`")),', "open: None,"),
    ("filters: a `*` import's module not named", NAMED, '                .map(|module| format!("{module}.{written}"))\n                .chain([written.clone()])', "                .take(0)\n                .chain([written.clone()])"),
    ("filters: a name imported from two places taken as certain", NAMED, "(names.len() > 1).then(|| {", "(names.len() > 9).then(|| {"),
    ("filters: an import past the top-level package named nothing", NAMED, "let unnamed = origins.iter().any(Option::is_none);", "let unnamed = false;"),
    ("filters: a name that is none taken", PLAN, ".filter(|text| is_dotted(text))", ".filter(|_| true)"),
    # The dead globs (task 35).
    ("globs: a dead glob passed over", GLOBS, "if !matches_any(glob, &kept)? && !may_match_unread(glob, project)? {", "if false {"),
    ("globs: a dead ignore passed over", GLOBS, "if !matches_any(glob, &walked)? && !may_match_unread(glob, project)? {", "if false {"),
    ("globs: a dead exclusion taken for a selector", GLOBS, 'selects: (step.name == "resideIn") != negated,', "selects: true,"),
    ("globs: a negated glob read as it is written", GLOBS, 'selects: (step.name == "resideIn") != negated,', 'selects: step.name == "resideIn",'),
    ("globs: an ignored file kept from the ignore's own globs", GLOBS, "        .chain(project.ignored.iter().map(String::as_str))\n", ""),
    ("globs: a dead glob beside a project with no Python", GLOBS, "    if project.source_empty() {\n        return Ok(dead);\n    }\n", ""),
    ("globs: ignored files not named", GLOBS, "    if ignored > 0 {", "    if false {"),
    ("globs: a link not named", GLOBS, 'if glob == left.path || glob.starts_with(&format!("{}/", left.path)) {', "if false {"),
    ("globs: left-out files not named", GLOBS, "        if matched > 0 {", "        if false {"),
    ("globs: files that are not Python not named", GLOBS, "    if let Some(first) = other.first() {", "    if let Some(first) = other.first().filter(|_| false) {"),
    ("globs: a folder not named", GLOBS, "    if !folder.is_empty() && kept()", "    if false && kept()"),
    ("globs: a hidden name not named", GLOBS, "    let hidden = Glob::new(glob, true)?;", "    let hidden = Glob::new(glob, false)?;"),
    ("globs: a glob from the working directory not named", GLOBS, "        && matches_any(rest, &kept().collect::<Vec<_>>())?\n", "        && false\n"),
    ("globs: the kernel drops the diagnosis", TERMINAL, "        dead_glob: evidence.dead_glob,\n", ""),
    ("globs: the kernel says a dead glob after the undecided", TERMINAL, "        } else if let Some(dead) = &out.dead_glob {", "        } else if let Some(dead) = out.dead_glob.as_ref().filter(|_| !undecided) {"),
    # The imports and what a rule asks of them (task 36).
    ("imports: `from m import x` names no submodule", IMPORTS, "if let Some(submodule) = &resolution.submodule {", "if let Some(submodule) = resolution.submodule.as_ref().filter(|_| false) {"),
    ("imports: `from m import x` names the submodule alone", IMPORTS, "let mut things = vec![self.thing(&resolution, name)];", "let mut things = Vec::new();\n        if resolution.submodule.is_none() {\n            things.push(self.thing(&resolution, name));\n        }"),
    ("imports: the package named before its submodule", IMPORTS, "for thing in imported.things.iter().rev() {", "for thing in &imported.things {"),
    ("imports: `from __future__` an import", IMPORTS, 'if import.level == 0 && import.module.as_deref() == Some("__future__") {', "if false {"),
    ("imports: an import for type checking passed over", IMPORTS, 'if import.level == 0 && import.module.as_deref() == Some("__future__") {', 'if import.context.type_checking || import.level == 0 && import.module.as_deref() == Some("__future__") {'),
    ("imports: an import in a function passed over", IMPORTS, 'if import.level == 0 && import.module.as_deref() == Some("__future__") {', 'if import.context.function || import.level == 0 && import.module.as_deref() == Some("__future__") {'),
    ("imports: a name matched by its letters", IMPORTS, "rest.is_empty() || rest.starts_with('.')", "true"),
    ("imports: a file reached through a link not the walk's", IMPORTS, "        if let Some(real) = is_walked(&real)\n", "        if let Some(real) = is_walked(&real).filter(|_| false)\n"),
    ("imports: an import through a link to what the walk does not read passed", IMPORTS, "                    (false, Some(_)) => Named::Unknown,", "                    (false, Some(_)) => Named::No,"),
    ("imports: an import through such a link allowed", IMPORTS, "                    (true, Some(_)) if every && matches!(target, Asked::Files(_)) => Named::Unknown,\n", ""),
    ("imports: one portion of a namespace package allows it", IMPORTS, "                        if every {", "                        if false {"),
    ("imports: a file named by one root alone", IMPORTS, "                names.extend(self.resolver.modules_of(&module));\n", "                names.extend(self.resolver.module_of(&module).map(|(name, _)| name));\n"),
    ("imports: a file named as the import names it alone", IMPORTS, "                names.extend(self.resolver.modules_of(&module));\n", "                drop(module);\n"),
    ("imports: a target named as the rule names it alone", IMPORTS, "        self.located(name, &resolution.found, resolution.origin).1\n", "        let _ = resolution;\n        BTreeSet::from([name.to_owned()])\n"),
    ("imports: a target placed as the project's, whoever's it is", IMPORTS, "self.located(name, &resolution.found, resolution.origin).1", "self.located(name, &resolution.found, Some(ModuleOrigin::Project)).1"),
    ("imports: where a path lies kept for whoever's it was asked of first", IMPORTS, "let key = (path.to_path_buf(), own);", "let key = (path.to_path_buf(), false);"),
    ("imports: the project's file third party by the path it is found by", IMPORTS, "*origin == Some(*asked) && place.paths.is_empty()", "*origin == Some(*asked)"),
    ("imports: an ignored file no file of the project", IMPORTS, "                if real.as_ref() == Some(&written) {", "                if false {"),
    ("imports: an unresolved import passes", IMPORTS, "                _ => Named::Unknown,\n", "                _ => Named::No,\n"),
    ("imports: an unresolved import of the layer not a violation", IMPORTS, "                Asked::Modules(asked) if names.first().is_some_and(|name| under(name, asked)) => {", "                Asked::Modules(asked) if names.is_empty() && under(\"\", asked) => {"),
    ("imports: an optional import never settled by its name", IMPORTS, "                    if optional\n", "                    if false\n"),
    ("imports: an optional import's submodule not asked of", IMPORTS, "!names.iter().any(|name| under(name, asked))", "!names.iter().take(1).any(|name| under(name, asked))"),
    ("imports: an optional import may be the standard library's", IMPORTS, "                Asked::Origin(ModuleOrigin::Stdlib) if optional => Named::No,\n", ""),
    ("imports: what the rule cannot judge passed over", JUDGE, "                    causes.extend(said.causes);\n", ""),
    ("imports: a module with no name has no element", JUDGE, "module.as_deref().unwrap_or(&file.file)", 'module.as_deref().unwrap_or("")'),
    ("targets: a glob that names no file passed over", IMPORTS, "if let Some(why) = globs::names_nothing(glob, self.project)? {", "if let Some(why) = globs::names_nothing(glob, self.project)?.filter(|_| false) {"),
    ("targets: a name no module has passed over", IMPORTS, "(Found::NotFound | Found::Declined { .. }, true) => None,", "(Found::NotFound | Found::Declined { .. }, _) => None,"),
    ("targets: an expired declaration passed over", IMPORTS, "            (_, false) => None,", "            (_, _) => None,"),
    ("targets: a stale declaration taken", PLAN, "    rule.missing_is_named()?;\n", ""),
    ("targets: only the first condition's", PLAN, "                PyArgs::Targets(targets) => Some(targets),\n                _ => None,\n            })\n            .flatten()", "                PyArgs::Targets(targets) => Some(targets),\n                _ => None,\n            })\n            .take(1)\n            .flatten()"),
    ("targets: said of a project with no Python", JUDGE, "        if !project.source_empty() {\n            let faults", "        if true {\n            let faults"),
    ("targets: a negated glob taken", TARGETS, "if glob.is_empty() || glob.starts_with('!') {", "if glob.is_empty() {"),
    ("targets: a glob taken for a module's name", TARGETS, "names.iter().find(|name| !is_dotted(name))", "names.iter().find(|name| name.is_empty())"),
    ("targets: an argument of stdlib() passed over", TARGETS, '"stdlib" | "thirdParty" if !args.is_empty() => Err', '"stdlib" | "thirdParty" if args.len() > 9 => Err'),
    # What a rule cannot judge (task 37).
    ("undecided: a subject the rule cannot judge passed over", JUDGE, "        violations.extend(subjects);\n", ""),
    ("undecided: an element a condition cannot judge passed over", JUDGE, "        violations.extend(elements);\n", ""),
    ("undecided: subjects not counted", JUDGE, "undecided: counted(subjects.len())?,", "undecided: 0,"),
    ("undecided: an unreadable folder passed over", JUDGE, "if globs::admit_under(filters, &self.project.ignore, &folder.path)? {", "if false {"),
    ("undecided: an unreadable folder a cause wherever it is", JUDGE, "if globs::admit_under(filters, &self.project.ignore, &folder.path)? {", "if true {"),
    ("undecided: an unreadable folder not disclosed", PROJECT, 'format!("a folder that cannot be read ({error})"),', "String::new(),"),
    ("undecided: the project's ignore not asked of an unreadable folder", GLOBS, "    for glob in ignore {\n        if matches_all_under(glob, folder)? {", "    for glob in ignore {\n        if false {"),
    ("undecided: a selector that may match an unreadable folder dead", GLOBS, "!matches_any(glob, &kept)? && !may_match_unread(glob, project)?", "!matches_any(glob, &kept)?"),
    ("undecided: an ignore that may match an unreadable folder dead", GLOBS, "!matches_any(glob, &walked)? && !may_match_unread(glob, project)?", "!matches_any(glob, &walked)?"),
    ("undecided: a target that may be in an unreadable folder dead", IMPORTS, "if globs::may_match_unread(glob, self.project)? {", "if false {"),
    ("undecided: a syntax error on the first line", PROJECT, ".line_index(TextSize::from(offset))", ".line_index(TextSize::from(0))"),
    ("undecided: a declined target passed over", IMPORTS, "            (Found::NotFound | Found::Declined { .. }, true) => None,\n", "            (Found::NotFound, true) | (Found::Declined { .. }, _) => None,\n"),
    ("undecided: an unresolved import allowed by its name", IMPORTS, "let broken = matches!(thing, Thing::Unplaced { .. }) && !imported.optional();", "let broken = false;"),
    ("undecided: `import_module` no import", IMPORTS, '    let asked = [\n        "importlib.import_module".to_owned(),', '    let asked = [\n        "importlib.imports".to_owned(),'),
    ("undecided: `__import__` no import", IMPORTS, '"__import__".to_owned()', '"__imports__".to_owned()'),
    ("undecided: an `import_module` a `*` import gives passed over", IMPORTS, "(read.resolved.qualified.is_some() || read.resolved.declined.is_some())", "read.resolved.qualified.is_some()"),
    ("undecided: what a package that sets its path may hold passed over", IMPORTS, "                Asked::Modules(asked) if under(name, asked) => Named::Unknown,", "                Asked::Modules(asked) if under(name, asked) => Named::No,"),
    ("undecided: what such a package may hold never allowed", IMPORTS, "if under(name, asked) && every => Named::Yes,", "if under(name, asked) && every => Named::No,"),
    ("undecided: what such a package may hold no file of the project", IMPORTS, "Asked::Files(_) if *origin == Some(ModuleOrigin::Project) => Named::Unknown,", "Asked::Files(_) if *origin == Some(ModuleOrigin::Project) => Named::No,"),
    ("undecided: such a package another's a file of the project", IMPORTS, "Asked::Files(_) if *origin == Some(ModuleOrigin::Project) => Named::Unknown,", "Asked::Files(_) => Named::Unknown,"),
    ("select: hands back an undecided selection", JUDGE, '        refuse_undecided(&undecided, Door::named("select()")).map_err(|error| error.message)?;\n', ""),
    ("select: hands back a dead glob's nothing", JUDGE, ".find(|glob| !(glob.selects && declared))", ".find(|_| false)"),
    ("select: a declared empty selection refused", JUDGE, ".find(|glob| !(glob.selects && declared))", ".find(|_| true)"),
    ("facts: a definition's first line its keyword's", FACTS, "            |first| self.line(first.expression.start()),", "            |_| self.keyword_line(stmt, decorators),"),
    ("facts: a decorator's name after one call taken off", FACTS, "                    named = &call.func;\n", "                    named = &call.func;\n                    break;\n"),
    ("a `*` import's decline bound as an import", NAMES, "        Origin::Declined(reason @ \"star-import\") => (\"none\", None, Some(*reason)),", "        Origin::Declined(reason @ \"star-import\") => (\"import\", None, Some(*reason)),"),
]


def copy_tree(into: pathlib.Path) -> None:
    # Fresh timestamps (`shutil.copy`, not `copy2`): a copy that kept the sources' would look older
    # than the last run's sabotaged build in the target folder, and Cargo would take that build.
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "clippy.toml"):
        shutil.copy(NATIVE / name, into / name)
    for name in ("crates", "vendor", "conformance/replay", "conformance/cases/py-facts", "conformance/cases/py-resolve",
                 "conformance/cases/py-rules"):
        # Links kept as links: the resolution fixture holds a dangling one on purpose.
        shutil.copytree(NATIVE / name, into / name, copy_function=shutil.copy, symlinks=True)
    # The one recorded file the kernel's unit tests build in (`report.rs`).
    (into / "conformance/cases/kernel").mkdir(parents=True)
    shutil.copy(NATIVE / "conformance/cases/kernel/dispatchRule.json", into / "conformance/cases/kernel/dispatchRule.json")


def run(tree: pathlib.Path, target: str) -> subprocess.CompletedProcess:
    """The crate's unit tests and its case runners, then the kernel's walk and reader tests: red if
    either is."""
    env = dict(os.environ, CARGO_TARGET_DIR=target)
    crate = subprocess.run(
        ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-py-native", "--lib", "--test", "facts_cases", "--test", "resolve_cases",
         "--test", "resolve_limits", "--test", "rule_cases"],
        cwd=tree, env=env, capture_output=True, text=True,
    )
    if crate.returncode != 0:
        return crate
    return subprocess.run(
        ["cargo", "test", "-q", "--offline", "--locked", "-p", "eess-kernel-native", "--lib", "--", "file_walk", "recorded_rule", "terminal"],
        cwd=tree, env=env, capture_output=True, text=True,
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", default=str(NATIVE / "target" / "sabotage"))
    parser.add_argument("only", nargs="?", default="")
    args = parser.parse_args()
    shared = {str(NATIVE / "target"), os.environ.get("CARGO_TARGET_DIR", "")}
    if str(pathlib.Path(args.target).resolve()) in {str(pathlib.Path(t).resolve()) for t in shared if t}:
        print("the sabotage copy builds in a target folder of its own, not the checkout's", file=sys.stderr)
        return 2
    rows = [row for row in ROWS if args.only in row[0]]
    with tempfile.TemporaryDirectory(prefix="eess-py-sabotage-") as tmp:
        tree = pathlib.Path(tmp)
        copy_tree(tree)
        originals = {path: (tree / path).read_text() for path in {row[1] for row in ROWS}}
        for what, path, old, _ in rows:
            if originals[path].count(old) != 1:
                print(f"row does not apply once: {what}", file=sys.stderr)
                return 2
        started = time.time()
        baseline = run(tree, args.target)
        if baseline.returncode != 0:
            print("the cases are red before any row:\n" + baseline.stdout + baseline.stderr, file=sys.stderr)
            return 2
        print(f"baseline green ({time.time() - started:.0f} s)")
        survived = []
        for what, path, old, new in rows:
            (tree / path).write_text(originals[path].replace(old, new))
            started = time.time()
            result = run(tree, args.target)
            (tree / path).write_text(originals[path])
            out = result.stdout + result.stderr
            differ = re.search(r"(\d+) of (\d+) differ", out)
            # Which test, and its first line of complaint, when no comparison counted.
            panicked = re.search(r"thread '([^']+)'[^\n]*panicked at [^\n]*\n([^\n]*)", out)
            if result.returncode == 0:
                verdict = "SURVIVED"
                survived.append(what)
            elif "error[" in out:
                verdict = "did not build"
                survived.append(what)
            else:
                verdict = "red: " + (differ.group(0) if differ else (f"{panicked.group(1)}: {panicked.group(2)[:60]}" if panicked else "red"))
            # Every test the row reds (`--no-fail-fast`), so which suite holds it can be read here.
            held = sorted(set(re.findall(r"thread '([^']+)'[^\n]*panicked", out)))
            print(f"{verdict:32} {time.time() - started:4.1f} s  {what}" + (f"  [held by: {', '.join(held)}]" if held else ""), flush=True)
    print(f"{len(rows) - len(survived)} of {len(rows)} rows red")
    return 1 if survived else 0


if __name__ == "__main__":
    sys.exit(main())
