//! A name followed to the class, the interface or the alias it is, across files (bug 1191): through the
//! file's own names and namespaces, its imports, and what another module hands out, by an `export`, by
//! `export =` or by `module.exports`.
use super::{At, Found, Heritage, RestFacts, TypeFact, World};
use crate::reader::leads::{Lead, Start};

/// A name that leads through more names than this leads nowhere.
const DEEPEST: u32 = 32;

impl RestFacts {
    /// The interfaces and the alias of one symbol, wherever they stand in the file.
    pub fn declared(&self, symbol: u32) -> impl Iterator<Item = &TypeFact> {
        let types = self.types.iter().chain(&self.inner_types);
        types.filter(move |t| t.symbol == symbol)
    }
}

impl<'p> World<'p> {
    /// What a heritage clause of `at` names.
    pub fn follow(&self, at: &At<'p>, heritage: &Heritage) -> Option<Found<'p>> {
        if heritage.root.is_none() {
            self.lose("a base that is an expression, not a name");
            return None;
        }
        let lead = Lead {
            start: heritage.start.clone()?,
            path: heritage.path.clone(),
        };
        self.led(at, &lead, &[], 0)
    }
    /// The same, through each alias of a type to the type it is: `type FC<P> = FunctionComponent<P>`. Where
    /// one names what is not found, that name as written.
    pub fn unaliased(&self, at: &At<'p>, heritage: &Heritage) -> Result<Found<'p>, String> {
        let mut at = at.clone();
        let mut heritage = heritage.clone();
        for _ in 0..DEEPEST {
            let Some(found) = self.follow(&at, &heritage) else {
                break;
            };
            let named = {
                let mut declared = found.at.facts().rest.declared(found.symbol);
                declared.find_map(|t| t.named.clone())
            };
            let Some(named) = named else {
                return Ok(found);
            };
            at = found.at;
            heritage = named;
        }
        Err(heritage.text)
    }
    /// What `path` is, read of the name `symbol` of a file.
    fn stands(&self, at: &At<'p>, symbol: u32, path: &[String], depth: u32) -> Option<Found<'p>> {
        if depth > DEEPEST {
            return None;
        }
        let facts = at.facts();
        if let Some(import) = facts.import_bindings.iter().find(|b| b.symbol == symbol) {
            let Some(module) = self.target(at, &import.specifier) else {
                self.lose("the module a name is imported from was not found");
                return None;
            };
            if import.namespace {
                return self.handed(&module, path, depth + 1);
            }
            let name = import.imported.as_deref().unwrap_or("default");
            return self.imported(&module, name, path, depth + 1);
        }
        if let Some(lead) = facts.leads.names.get(&symbol) {
            return self.led(at, lead, path, depth);
        }
        let Some((name, rest)) = path.split_first() else {
            let found = Found {
                at: at.clone(),
                symbol,
            };
            let is = found.class().is_some() || facts.rest.declared(symbol).next().is_some();
            return is.then_some(found);
        };
        let members = facts.leads.members.get(&symbol)?.iter();
        members
            .filter(|(member, _)| member == name)
            .find_map(|(_, lead)| self.led(at, lead, rest, depth))
    }
    /// What `path` is, read of what a name leads to.
    fn led(&self, at: &At<'p>, lead: &Lead, path: &[String], depth: u32) -> Option<Found<'p>> {
        let path = [&lead.path, path].concat();
        match &lead.start {
            Start::Symbol(symbol) => self.stands(at, *symbol, &path, depth + 1),
            Start::Module(specifier) => self.handed(&self.target(at, specifier)?, &path, depth + 1),
        }
    }
    /// What `path` is, read of the name `name` that is imported from a module. A CommonJS module's default is
    /// the module, unless it says that it was an ES module.
    fn imported(
        &self,
        module: &At<'p>,
        name: &str,
        path: &[String],
        depth: u32,
    ) -> Option<Found<'p>> {
        let commonjs = &module.facts().commonjs;
        let whole = name == "default"
            && self.project.takes_js.synthetic_default
            && !commonjs.is_empty()
            && !commonjs.iter().any(|e| e.name == "__esModule");
        if whole {
            return self.handed(module, path, depth);
        }
        let name = std::iter::once(name.to_string());
        let path: Vec<String> = name.chain(path.iter().cloned()).collect();
        self.handed(module, &path, depth)
    }
    /// What `path` is, read of a module; with none, the value that the module is.
    fn handed(&self, at: &At<'p>, path: &[String], depth: u32) -> Option<Found<'p>> {
        if depth > DEEPEST {
            return None;
        }
        let facts = at.facts();
        let leads = &facts.leads;
        let whole = |path| self.led(at, leads.whole.as_ref()?, path, depth);
        let Some((name, rest)) = path.split_first() else {
            return whole(path);
        };
        if let Some(export) = facts.exports.iter().find(|e| e.name == *name) {
            if let Some(symbol) = export.local {
                return self.stands(at, symbol, rest, depth + 1);
            }
            let module = self.target(at, export.from.as_deref()?)?;
            return match export.imported.as_deref()? {
                "*" => self.handed(&module, rest, depth + 1),
                imported => self.imported(&module, imported, rest, depth + 1),
            };
        }
        if let Some(lead) = leads.handed.get(name) {
            return self.led(at, lead, rest, depth);
        }
        let spread = || {
            let mut spread = leads.spread.iter().rev();
            spread.find_map(|lead| self.led(at, lead, path, depth))
        };
        let forwarded = || {
            // An `export *` hands on no `default`.
            let stars = facts
                .exports
                .iter()
                .filter(|e| e.name == "*" && name != "default");
            stars
                .filter_map(|star| self.target(at, star.from.as_deref()?))
                .find_map(|module| self.handed(&module, path, depth + 1))
        };
        // A module that hands out no `default` is its own.
        let itself = || {
            let is = name == "default" && (leads.whole.is_some() || !leads.handed.is_empty());
            is.then(|| self.handed(at, rest, depth + 1)).flatten()
        };
        let read = whole(path).or_else(spread);
        read.or_else(itself).or_else(forwarded)
    }
}
