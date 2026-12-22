// Só o que os testes usam; o projeto não depende de @types/node.
declare module "node:test" {
  export function test(name: string, run: () => void | Promise<void>): void;
}
declare module "node:assert/strict" {
  const assert: {
    equal(actual: unknown, expected: unknown): void;
    deepEqual(actual: unknown, expected: unknown): void;
    match(actual: string, expected: RegExp): void;
    doesNotMatch(actual: string, expected: RegExp): void;
    rejects(run: Promise<unknown>): Promise<void>;
  };
  export default assert;
}
