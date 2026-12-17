import { evaluateDestructiveCommand, evaluateWindowsDestructiveCommand } from "./security-policy.js";
export class OpenCodeV2HookError extends Error {
    kind;
    constructor(kind, message) {
        super(message);
        this.kind = kind;
        this.name = "OpenCodeV2HookError";
    }
}
/** Registers the V2 `ctx.tool.hook("execute.before", ...)` plugin adapter. */
export async function registerOpenCodeV2Hooks(shell, ctx) {
    try {
        await ctx.tool.hook("execute.before", (event) => inspectV2Event(shell, event));
    }
    catch (error) {
        if (error instanceof OpenCodeV2HookError)
            throw error;
        throw runtimeFailure(error);
    }
}
function inspectV2Event(shell, event) {
    let tool;
    let input;
    try {
        if (!event || typeof event !== "object")
            throw new OpenCodeV2HookError("unsupported", "OpenCode V2 execute.before event is not an object.");
        tool = event.tool;
        input = event.input;
    }
    catch (error) {
        if (error instanceof OpenCodeV2HookError)
            throw error;
        throw runtimeFailure(error);
    }
    if (typeof tool !== "string") {
        throw new OpenCodeV2HookError("unsupported", "OpenCode V2 execute.before event has no supported tool name.");
    }
    if (tool !== "bash")
        return;
    if (!input || typeof input !== "object" || !("command" in input)) {
        throw new OpenCodeV2HookError("unsupported", "OpenCode V2 shell event has no supported command payload.");
    }
    let command;
    try {
        command = input.command;
    }
    catch (error) {
        throw runtimeFailure(error);
    }
    if (typeof command !== "string") {
        throw new OpenCodeV2HookError("unsupported", "OpenCode V2 shell command must be a string.");
    }
    try {
        const decision = shell === "windows-auto" ? evaluateWindowsDestructiveCommand(command) : evaluateDestructiveCommand(shell, command);
        if (decision.action === "block")
            throw new OpenCodeV2HookError("block", decision.reason);
        if (decision.action === "unsupported")
            throw new OpenCodeV2HookError("unsupported", decision.reason);
    }
    catch (error) {
        if (error instanceof OpenCodeV2HookError)
            throw error;
        throw runtimeFailure(error);
    }
}
function runtimeFailure(error) {
    return new OpenCodeV2HookError("runtime-failure", `OpenCode V2 security hook failed: ${error instanceof Error ? error.message : String(error)}`);
}
