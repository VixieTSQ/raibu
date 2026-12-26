import type { Validator, OptionalProperty, ObjectType } from 'convex/values';
import { pick } from 'lodash-es';
import { type Overwrite, overwrite } from './overwrite';
import { z } from 'zod/v4';
import { zodToConvexFields } from './zodToConvex';

export type FunctionArgsInput<ArgsValidator extends FunctionArgs<any, any>> = Parameters<
	ArgsValidator['validate']
>['0'];
export type FunctionArgsOutput<ArgsValidator extends FunctionArgs<any, any>> = NonNullable<
	ReturnType<ArgsValidator['validate']>['args']
>;

export type FunctionArgsOverwriteConvex<
	ArgsValidator,
	Schema extends Record<string, Validator<any, OptionalProperty, any>>
> =
	ArgsValidator extends FunctionArgs<infer OriginalConvexSchema, infer OriginalZodSchema>
	? FunctionArgs<Overwrite<OriginalConvexSchema, Schema>, OriginalZodSchema>
	: never;
export type FunctionArgsOverwriteZod<ArgsValidator, Schema extends Record<string, z.ZodType>> =
	ArgsValidator extends FunctionArgs<infer OriginalConvexSchema, infer OriginalZodSchema>
	? FunctionArgs<OriginalConvexSchema, Overwrite<OriginalZodSchema, Schema>>
	: never;

export class FunctionArgs<
	ConvexSchema extends Record<string, Validator<any, OptionalProperty, any>>,
	ZodSchema extends Record<string, z.ZodType>
> {
	public static empty = new FunctionArgs({}, {});
	private constructor(
		private convexSchema: ConvexSchema,
		private zodSchema: ZodSchema
	) { }

	public overwriteZod = <Args extends Record<string, z.ZodType>>(
		args: Args
	): FunctionArgsOverwriteZod<this, Args> =>
		new FunctionArgs(this.convexSchema, overwrite(this.zodSchema, args)) as any;
	public overwriteConvex = <Args extends Record<string, Validator<any, OptionalProperty, any>>>(
		args: Args
	): FunctionArgsOverwriteConvex<this, Args> =>
		new FunctionArgs(overwrite(this.convexSchema, args), this.zodSchema) as any;

	public validate = (
		args: Overwrite<ObjectType<ConvexSchema>, z.input<z.ZodObject<ZodSchema, z.core.$strict>>>
	) => {
		const zodSchema = z.strictObject(this.zodSchema);
		const zodFields = pick(args, Object.keys(this.zodSchema) as (keyof typeof this.zodSchema)[]);

		const result = zodSchema.safeParse(zodFields);
		if (!result.success) {
			return { status: 'error' as const, error: z.treeifyError(result.error) };
		}

		return { status: 'success' as const, args: overwrite(args, result.data) };
	};

	public toConvexValidator = () => overwrite(this.convexSchema, zodToConvexFields(this.zodSchema));
}

export const createArgs = <Args extends Record<string, Validator<any, OptionalProperty, any>>>(
	args: Args
) => FunctionArgs.empty.overwriteConvex(args);
export const createZodArgs = <Args extends Record<string, z.ZodType>>(args: Args) =>
	FunctionArgs.empty.overwriteZod<Args>(args);
