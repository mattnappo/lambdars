use std::collections::HashMap;

type Scope = HashMap<Var, u32>;

/// A variable used in a lambda expression.
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub struct Var {
    pub name: String,
    ident: Option<u32>,
}

impl Var {
    fn new(s: impl AsRef<str>) -> Self {
        Var {
            name: s.as_ref().to_string(),
            ident: None,
        }
    }

    fn with_ident(&self, label: u32) -> Self {
        Var {
            name: self.name.clone(),
            ident: Some(label),
        }
    }

    fn code(&self) -> String {
        match self.ident {
            Some(i) => format!("{}{i}", self.name),
            None => format!("{}", self.name),
        }
    }
}

/// An untyped lambda expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// An expression consisting of just a single variable.
    Variable(Var),
    /// An expression of the form `lambda <var> . <expr>`.
    Abstraction(Var, Box<Expr>),
    /// An expression of the form `(M N)`.
    Application(Box<Expr>, Box<Expr>),
}

impl Expr {
    /// Helper method to construct a variable expression.
    pub fn variable(s: impl AsRef<str>) -> Self {
        Expr::Variable(Var::new(s))
    }

    /// Helper method to construct an abstraction expression.
    pub fn abstraction(s: impl AsRef<str>, e: Expr) -> Self {
        Expr::Abstraction(Var::new(s), Box::new(e))
    }

    /// Helper method to construct an application expression.
    pub fn application(e1: Expr, e2: Expr) -> Self {
        Expr::Application(Box::new(e1), Box::new(e2))
    }

    /// Print an expression as a string in this language.
    pub fn code(&self) -> String {
        use Expr::*;
        match self {
            Variable(v) => v.code(),
            Abstraction(v, e) => format!("(\\{}. {})", v.code(), &*e.code()),
            Application(e1, e2) => format!("({} {})", &*e1.code(), &*e2.code()),
        }
    }

    /// Reduce a lambda expression.
    pub fn eval(&self) -> Expr {
        let mut next_id = 0;
        self.canonicalize_inner(&HashMap::new(), &mut next_id)
            .eval_inner(&mut next_id)
    }
}

impl Expr {
    fn freshen(&self, rename: &HashMap<u32, u32>, next_id: &mut u32) -> Expr {
        use Expr::*;
        match self {
            Variable(v) => {
                let new_v = v
                    .ident
                    .and_then(|id| rename.get(&id))
                    .map(|&new_id| v.with_ident(new_id))
                    .unwrap_or_else(|| v.clone());
                Variable(new_v)
            }
            Abstraction(v, body) => {
                *next_id += 1;
                let new_id = *next_id;
                let mut new_rename = rename.clone();
                if let Some(old_id) = v.ident {
                    new_rename.insert(old_id, new_id);
                }
                Abstraction(
                    v.with_ident(new_id),
                    Box::new(body.freshen(&new_rename, next_id)),
                )
            }
            Application(e1, e2) => Application(
                Box::new(e1.freshen(rename, next_id)),
                Box::new(e2.freshen(rename, next_id)),
            ),
        }
    }

    fn sub(&self, var: &Var, e: &Expr, next_id: &mut u32) -> Expr {
        use Expr::*;
        match self {
            ev @ Variable(v) => match (var.ident, v.ident) {
                (Some(i), Some(j)) if i == j => e.freshen(&HashMap::new(), next_id),
                _ => ev.clone(),
            },
            Abstraction(v, f) => {
                if var.ident.is_some() && var.ident == v.ident {
                    Abstraction(v.clone(), f.clone())
                } else {
                    Abstraction(v.clone(), Box::new(f.sub(var, e, next_id)))
                }
            }
            Application(e1, e2) => Application(
                Box::new(e1.sub(var, e, next_id)),
                Box::new(e2.sub(var, e, next_id)),
            ),
        }
    }

    fn canonicalize_inner(&self, scope: &Scope, next_id: &mut u32) -> Expr {
        use Expr::*;
        match self {
            Abstraction(v, e) => {
                *next_id += 1;
                let id = *next_id;
                let mut new_scope = scope.clone();
                new_scope.insert(v.clone(), id);

                let ec = e.canonicalize_inner(&new_scope, next_id);
                Abstraction(v.with_ident(id), Box::new(ec))
            }
            Application(e1, e2) => {
                let e1c = e1.canonicalize_inner(scope, next_id);
                let e2c = e2.canonicalize_inner(scope, next_id);
                Application(Box::new(e1c), Box::new(e2c))
            }
            Variable(var) => {
                let lookup = scope
                    .get(var)
                    .map(|t| var.with_ident(*t))
                    .unwrap_or_else(|| var.clone());
                Variable(lookup)
            }
        }
    }

    /// Canonicalize bound variables to avoid binding issues.
    #[cfg(test)]
    fn canonicalize(&self) -> Expr {
        let mut next_id = 0;
        self.canonicalize_inner(&HashMap::new(), &mut next_id)
    }

    /// Evaluate an expression by performing beta-reduction and alpha-renaming
    /// when necessary.
    fn eval_inner(&self, next_id: &mut u32) -> Expr {
        use Expr::*;
        match self.clone() {
            Application(e1, e2) => {
                let e1 = e1.eval_inner(next_id);
                let e2 = e2.eval_inner(next_id);
                match e1 {
                    Abstraction(var, e) => e.sub(&var, &e2, next_id).eval_inner(next_id),
                    _ => Application(Box::new(e1), Box::new(e2)),
                }
            }
            other => other,
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Helper for testing.
    pub fn eval(e: &Expr) -> Expr {
        let reduced = e.eval();
        println!("{} --> {}", e.code(), reduced.code());
        println!("reduced: {:#?}", reduced);
        reduced
    }

    #[test]
    fn test_expr1() {
        // \x.x
        let id_fn = Expr::abstraction("x", Expr::variable("x"));

        // (\x.x) y
        let apply_y = Expr::application(id_fn, Expr::variable("y"));

        dbg!(&apply_y);
        println!("{}", apply_y.code());
    }

    #[test]
    fn test_expr2() {
        let part = Expr::abstraction("x", Expr::variable("y"));

        // \x. \y. x
        let true_fn = Expr::abstraction("x", part);
        eval(&true_fn);

        // (\x. (\y. x)) a
        let apply_true = Expr::application(true_fn, Expr::variable("a"));
        eval(&apply_true);

        dbg!(&apply_true);
        println!("{}", apply_true.code());
    }

    #[test]
    fn test_canonicalize() {
        // (\x.x) y
        let id_fn = Expr::abstraction("x", Expr::variable("x"));
        let apply_y = Expr::application(id_fn.clone(), Expr::variable("y"));

        let c = apply_y.canonicalize();
        println!("{}", c.code());

        // (\x. (\x. x) x) x
        let x = Expr::variable("x");

        let f = Expr::application(
            Expr::abstraction("x", Expr::application(id_fn, x.clone())),
            x,
        );
        println!("{}", f.code());

        let c = f.canonicalize();
        println!("{}", c.code());
    }

    #[test]
    fn test_eval1() {
        // (\x.x) y
        let id_fn = Expr::abstraction("x", Expr::variable("x"));
        let apply_y = Expr::application(id_fn, Expr::variable("y"));
        eval(&apply_y);
    }

    #[test]
    fn test_eval2() {
        // \x. x (\x. x) (\x. x x)
        let inner_abstraction1 = Expr::abstraction("x", Expr::variable("x"));
        let inner_abstraction2 = Expr::abstraction(
            "x",
            Expr::application(Expr::variable("x"), Expr::variable("x")),
        );
        let application1 = Expr::application(inner_abstraction1, inner_abstraction2);
        let body = Expr::application(Expr::variable("x"), application1);
        let outer_abstraction = Expr::abstraction("x", body);

        // [ \x. x (\x. x) (\x. x x) ] a
        // -> a (\x.x) (\x. x x)
        // -> a (\x. x x)
        let apply = Expr::application(outer_abstraction.clone(), Expr::variable("a"));
        eval(&apply);
        {
            let id = Expr::abstraction("x", Expr::variable("x"));
            let copy = Expr::abstraction(
                "y",
                Expr::application(Expr::variable("y"), Expr::variable("y")),
            );
            let f = Expr::abstraction(
                "x",
                Expr::application(Expr::variable("x"), Expr::application(id, copy)),
            );
            let g = Expr::application(f, Expr::variable("a"));
            eval(&g);
        }
    }

    #[test]
    fn test_eval3() {
        let id1 = Expr::abstraction("x", Expr::variable("x"));
        let id2 = Expr::abstraction("y", Expr::abstraction("x", Expr::variable("x")));
        let f = Expr::application(id1, id2);
        eval(&f);
    }

    #[test]
    fn test_eval4() {
        // (x \y. (\x.x))
        let id1 = Expr::variable("x");
        let id2 = Expr::abstraction("y", Expr::abstraction("x", Expr::variable("x")));
        let id3 = Expr::application(id2, Expr::variable("a"));
        let f = Expr::application(id1, id3);
        eval(&f);
    }

    #[test]
    fn test_eval5() {
        // (x \y. (\x.x))
        let id1 = Expr::variable("x");
        let id2 = Expr::abstraction("y", Expr::abstraction("x", Expr::variable("x")));
        let id3 = Expr::application(id2, Expr::variable("a"));
        let f = Expr::application(id1, id3);
        eval(&f);
    }

    #[test]
    fn test_complex() {
        // ((\f.(\x.f (\y.(\z.y (z z)) (\w.x (w w))))) (\p.(\q.p (q q)))) (\a.\b.a)
        let inner_abstraction1 = Expr::abstraction("w", Expr::variable("w"));
        let middle_abstraction = Expr::abstraction("z", inner_abstraction1.clone());
        let inner_application = Expr::application(
            Expr::variable("f"),
            Expr::application(Expr::variable("y"), Expr::variable("y")),
        );
        let inner_abstraction = Expr::abstraction("x", inner_application);
        let application1 = Expr::application(inner_abstraction, middle_abstraction.clone());
        let body = Expr::application(application1, Expr::variable("f"));
        let outer_abstraction = Expr::abstraction("f", body);
        let final_application = Expr::application(outer_abstraction, middle_abstraction);

        let output = Expr::application(final_application, Expr::variable("t"));
        eval(&output);
    }
}
