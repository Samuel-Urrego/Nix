import { evaluateDestructiveCommand, evaluateWindowsDestructiveCommand } from "./security-policy.js";
export class OpenCodeV1HookError extends Error {
    kind;
    constructor(kind, message) {
        super(message);
        this.kind = kind;
        this.name = "OpenCodeV1HookError";
    }
}
/** Builds the V1 `tool.execute.before` hook with V1's input/output callback contract. */
export function createOpenCodeV1Hooks(shell) {
    return {
        "tool.execute.before": async (input, output) => {
            let tool;
            let args;
            try {
                if (!input || typeof input !== "object") {
                    throw new OpenCodeV1HookError("unsupported", "OpenCode V1 tool event is not a supported object.");
                }
                tool = input?.tool;
                args = output?.args;
            }
            catch (error) {
                if (error instanceof OpenCodeV1HookError)
                    throw error;
                throw runtimeFailure(error);
            }
            if (typeof tool !== "string") {
                throw new OpenCodeV1HookError("unsupported", "OpenCode V1 tool event has no supported tool name.");
            }
            if (tool !== "bash")
                return;
            if (!args || typeof args !== "object" || !("command" in args)) {
                throw new OpenCodeV1HookError("unsupported", "OpenCode V1 shell event has no supported command payload.");
            }
            let command;
            try {
                command = args.command;
            }
            catch (error) {
                throw runtimeFailure(error);
            }
            if (typeof command !== "string") {
                throw new OpenCodeV1HookError("unsupported", "OpenCode V1 shell command must be a string.");
            }
            try {
                const decision = shell === "windows-auto" ? evaluateWindowsDestructiveCommand(command) : evaluateDestructiveCommand(shell, command);
                if (decision.action === "block")
                    throw new OpenCodeV1HookError("block", decision.reason);
                if (decision.action === "unsupported")
                    throw new OpenCodeV1HookError("unsupported", decision.reason);
            }
            catch (error) {
                if (error instanceof OpenCodeV1HookError)
                    throw error;
                throw runtimeFailure(error);
            }
        },
    };
}
function runtimeFailure(error) {
    return new OpenCodeV1HookError("runtime-failure", `OpenCode V1 security hook failed: ${error instanceof Error ? error.message : String(error)}`);
}
