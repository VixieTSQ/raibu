import type { Infer, ObjectType, PropertyValidators, Validator } from 'convex/values';
import {
	type ActionCtx,
	type DatabaseReader,
	type DatabaseWriter,
	type MutationCtx,
	type QueryCtx
} from '../_generated/server';
import { type Expand, type BetterOmit, omit } from 'convex-helpers';
import type { FunctionArgs, FunctionArgsOutput, FunctionArgsInput } from './args';
import type { MaybePromise } from '../utils';
import { DatabaseReaderWithTriggers, DatabaseWriterWithTriggers } from './triggers';
import z from 'zod/v4';
import { triggers } from '../schema';

export type ReaderCtx = { db: DatabaseReader };
export type WriterCtx = { db: DatabaseWriter };
export type RunMutationCtx = { runMutation: MutationCtx['runMutation'] };
export type SchedulerCtx = { scheduler: MutationCtx['scheduler'] };

export type NullToUndefinedOrNull<T> = T extends null ? T | undefined | void : T;

export type ReturnValueForOptionalValidator<
	ReturnsValidator extends Validator<any, any, any> | PropertyValidators | void
> = [ReturnsValidator] extends [Validator<any, any, any>]
	? NullToUndefinedOrNull<Infer<ReturnsValidator>>
	: [ReturnsValidator] extends [PropertyValidators]
	? NullToUndefinedOrNull<ObjectType<ReturnsValidator>>
	: any;

export const baseDatabaseMod = <
	Ctx extends QueryCtx | MutationCtx,
	ArgsValidator extends FunctionArgs<any, any>,
	ReturnValue
>(
	args: ArgsValidator,
	handler: (
		ctx: Expand<BetterOmit<Ctx, 'auth'>>,
		args: FunctionArgsOutput<ArgsValidator>
	) => MaybePromise<ReturnValue>
) => ({
	args: args.toConvexValidator(),
	handler: async (
		ctx: Ctx,
		argsInput: FunctionArgsInput<ArgsValidator>
	): Promise<
		ArgsValidator extends FunctionArgs<any, infer ZodSchema>
		? ZodSchema extends Record<any, never>
		? Awaited<ReturnValue>
		: // eslint-disable-next-line @typescript-eslint/no-empty-object-type
		| z.core.$ZodErrorTree<z.core.$InferObjectOutput<ZodSchema, {}>, string>
		| Awaited<ReturnValue>
		: never
	> => {
		if ('runMutation' in ctx) {
			ctx.db = new DatabaseWriterWithTriggers({ ...ctx }, triggers);
		} else {
			ctx.db = new DatabaseReaderWithTriggers({ ...ctx }, triggers);
		}

		const validationResult = args.validate(argsInput);
		if (validationResult.status === 'error') return validationResult.error as any;

		return (await handler(
			omit(ctx, ['auth']),
			validationResult.args as FunctionArgsOutput<ArgsValidator>
		)) as any;
	}
});

export const baseActionMod = <
	ArgsValidator extends FunctionArgs<any, any>,
	ReturnsValidator extends PropertyValidators | Validator<any, 'required', any> | void,
	ReturnValue extends ReturnValueForOptionalValidator<ReturnsValidator>
>(
	args: ArgsValidator,
	handler: (
		ctx: Expand<BetterOmit<ActionCtx, 'auth'>>,
		args: FunctionArgsOutput<ArgsValidator>
	) => MaybePromise<ReturnValue>,
	returnsValidator?: ReturnsValidator
) => ({
	args: args.toConvexValidator(),
	handler: async (
		ctx: ActionCtx,
		argsInput: FunctionArgsInput<ArgsValidator>
	): Promise<
		ArgsValidator extends FunctionArgs<any, infer ZodSchema>
		? ZodSchema extends Record<any, never>
		? Awaited<ReturnValue>
		: // eslint-disable-next-line @typescript-eslint/no-empty-object-type
		| z.core.$ZodErrorTree<z.core.$InferObjectOutput<ZodSchema, {}>, string>
		| Awaited<ReturnValue>
		: never
	> => {
		const validationResult = args.validate(argsInput);
		if (validationResult.status === 'error') return validationResult.error as any;

		return (await handler(
			omit(ctx, ['auth']),
			validationResult.args as FunctionArgsOutput<ArgsValidator>
		)) as any;
	},
	returns: returnsValidator
});
