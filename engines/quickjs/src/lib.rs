use rquickjs::context::EvalOptions;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Runtime, Value};

wit_bindgen::generate!({
    path: "../script.wit",
    world: "engine",
});

const FILE: &str = "your-script";
const STACK_BYTES: usize = 512 * 1024;
const PRELUDE: &str = r#"
globalThis.mozaic = ((call) => new Proxy({}, {
  get: (_, name) => typeof name === "string" && name !== "then"
    ? async (args) => JSON.parse(call(name, JSON.stringify(args ?? {})))
    : undefined,
}))(__call);
delete globalThis.__call;
"#;

struct Engine;

impl Guest for Engine {
    fn run(script: String) -> Result<String, Failure> {
        let runtime = Runtime::new().map_err(plain)?;
        runtime.set_max_stack_size(STACK_BYTES);
        let context = Context::full(&runtime).map_err(plain)?;
        context.with(|ctx| {
            prepare(&ctx).catch(&ctx).map_err(failure)?;
            evaluate(&ctx, &script).catch(&ctx).map_err(failure)
        })
    }
}

export!(Engine);

fn call_mozaic<'js>(ctx: Ctx<'js>, tool: String, arguments: String) -> rquickjs::Result<String> {
    call(&tool, &arguments).map_err(|reason| Exception::throw_message(&ctx, &reason))
}

fn prepare(ctx: &Ctx<'_>) -> rquickjs::Result<()> {
    ctx.globals()
        .set("__call", Function::new(ctx.clone(), call_mozaic)?)?;
    ctx.eval::<(), _>(PRELUDE)
}

fn evaluate(ctx: &Ctx<'_>, script: &str) -> rquickjs::Result<String> {
    let mut options = EvalOptions::default();
    options.strict = false;
    options.filename = Some(FILE.to_owned());
    let answer: Value = ctx
        .eval_with_options::<rquickjs::Promise, _>(
            format!("(async () => {{\n{script}\n}})()"),
            options,
        )?
        .finish()?;
    Ok(match ctx.json_stringify(answer)? {
        Some(text) => text.to_string()?,
        None => "null".to_owned(),
    })
}

fn plain(error: rquickjs::Error) -> Failure {
    Failure {
        message: error.to_string(),
        line: None,
    }
}

fn failure(error: CaughtError<'_>) -> Failure {
    match error {
        CaughtError::Exception(exception) => Failure {
            line: exception.stack().as_deref().and_then(line_in),
            message: exception.message().unwrap_or_else(|| "Error".to_owned()),
        },
        CaughtError::Value(value) => Failure {
            message: format!("the script threw {}", shown(&value)),
            line: None,
        },
        CaughtError::Error(rquickjs::Error::WouldBlock) => Failure {
            message: "the script waits for a promise that nothing resolves".to_owned(),
            line: None,
        },
        CaughtError::Error(error) => plain(error),
    }
}

fn shown(value: &Value<'_>) -> String {
    value
        .ctx()
        .json_stringify(value.clone())
        .ok()
        .flatten()
        .and_then(|text| text.to_string().ok())
        .unwrap_or_else(|| "a value with no JSON form".to_owned())
}

fn line_in(stack: &str) -> Option<u32> {
    let (_, after) = stack.split_once("your-script:")?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u32>().ok()?.checked_sub(1)
}
