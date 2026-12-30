export interface CargoOutput {
  readonly targetDirectory: string;
  readonly target: string | null;
  readonly profile: string;
  readonly directory: string;
}

export function cargoOutput(args: readonly string[], options?: {
  readonly cwd?: string;
  readonly env?: NodeJS.ProcessEnv;
}): CargoOutput;

export function option(args: readonly string[], name: string, short?: string): string | undefined;
