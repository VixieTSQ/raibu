import type { TableNamesInDataModel } from 'convex/server';
import {
	v,
	type GenericValidator,
	type VUnion,
	type VId,
	type VString,
	type VFloat64,
	type VInt64,
	type VBoolean,
	type VNull,
	type VAny,
	type VArray,
	type VObject,
	type VLiteral,
	type VOptional,
	type Validator,
	type VRecord
} from 'convex/values';
import {
	ZodTemplateLiteral,
	ZodString,
	ZodNumber,
	ZodNaN,
	ZodBigInt,
	ZodBoolean,
	ZodNull,
	ZodTransform,
	ZodAny,
	ZodUnknown,
	ZodSuccess,
	ZodArray,
	ZodObject,
	ZodUnion,
	ZodTuple,
	ZodLazy,
	ZodLiteral,
	ZodEnum,
	ZodOptional,
	ZodNullable,
	ZodDefault,
	ZodRecord,
	ZodReadonly,
	ZodPipe,
	ZodCustom,
	ZodDiscriminatedUnion
} from 'zod/v4';
import { z } from 'zod/v4';
import type { DataModel, Id } from '../_generated/dataModel';
import { assert } from '../utils';

const zidSymbol = Symbol('zid');
export const zid = <TableName extends TableNamesInDataModel<DataModel>>(tableName: TableName) => {
	const zid = z.custom<Id<TableName>>((data) => typeof data === 'string');
	const withSymbol = zid as typeof zid & {
		_zid: { check: typeof zidSymbol; tableName: TableName };
	};
	withSymbol._zid = { check: zidSymbol, tableName };

	return withSymbol;
};
type Zid<TableName extends TableNamesInDataModel<DataModel> = TableNamesInDataModel<DataModel>> =
	ReturnType<typeof zid<TableName>>;
const zodToConvex = <Z extends z.core.$ZodType>(zod: Z): ConvexValidatorFromZod<Z> => {
	if (zod instanceof ZodTemplateLiteral || zod instanceof ZodString) {
		return v.string() as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodNumber || zod instanceof ZodNaN) {
		return v.number() as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodBigInt) {
		return v.int64() as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodBoolean) {
		return v.boolean() as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodNull) {
		return v.null() as ConvexValidatorFromZod<Z>;
	} else if (
		zod instanceof ZodTransform ||
		zod instanceof ZodAny ||
		zod instanceof ZodUnknown ||
		zod instanceof ZodTransform
	) {
		return v.any() as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodSuccess) {
		return zodToConvex(zod.unwrap()) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodArray) {
		const inner = zodToConvex(zod.element);
		if ((inner as any).isOptional === 'optional') {
			throw new Error('Arrays of optional values are not supported');
		}

		return v.array(inner) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodObject) {
		return v.object(zodToConvexFields(zod.shape)) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodUnion) {
		return v.union(...zod.options.map((v) => zodToConvex(v))) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodTuple) {
		const allTypes = zod._zod.def.items.map((v) => zodToConvex(v));
		if (zod._zod.def.rest) {
			allTypes.push(zodToConvex(zod._zod.def.rest));
		}
		return v.array(v.union(...allTypes)) as unknown as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodLazy) {
		return zodToConvex(zod.unwrap()) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodLiteral) {
		const allVariants = Array(...zod.values).map((variant) => {
			assert(typeof variant !== 'symbol' && typeof variant !== 'undefined' && variant !== null);

			return v.literal(variant);
		});

		return v.union(...allVariants) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodEnum) {
		return v.union(
			...zod.options.map((l: string | number) => v.literal(l))
		) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodOptional) {
		return v.optional(zodToConvex(zod.unwrap())) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodNullable) {
		const nullable = zod.unwrap();
		if (nullable instanceof ZodOptional) {
			return v.optional(
				v.union(zodToConvex(nullable.unwrap()), v.null())
			) as ConvexValidatorFromZod<Z>;
		}

		return v.union(zodToConvex(nullable), v.null()) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodDefault) {
		const withDefault = zodToConvex(zod.unwrap());
		if ((withDefault as any).isOptional === 'optional') {
			return withDefault as ConvexValidatorFromZod<Z>;
		}

		return v.optional(withDefault) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodRecord) {
		const keyType = zodToConvex(zod.keyType) as ConvexValidatorFromZod<Z>;

		const ensureStringOrId = (validator: GenericValidator): any => {
			if (validator.kind === 'union') {
				return v.union(...validator.members.map(ensureStringOrId));
			}
			assert(validator.kind === 'string' || validator.kind === 'id');

			return validator;
		};

		return v.record(
			ensureStringOrId(keyType),
			zodToConvex(zod.valueType) as ConvexValidatorFromZod<Z>
		) as unknown as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodReadonly) {
		return zodToConvex(zod._zod.def.innerType) as ConvexValidatorFromZod<Z>;
	} else if (zod instanceof ZodPipe) {
		return zodToConvex(zod.in) as ConvexValidatorFromZod<Z>;
	} else if (
		zod instanceof ZodCustom &&
		'_zid' in zod &&
		typeof zod._zid === 'object' &&
		zod._zid !== null &&
		'check' in zod._zid &&
		zod._zid.check === zidSymbol
	) {
		return v.id((zod as unknown as Zid<any>)._zid.tableName) as ConvexValidatorFromZod<Z>;
	} else {
		throw new Error(`Unknown zod type: ${zod._zod.def.type}`);
	}
};
export const zodToConvexFields = <Z extends Record<string, z.ZodType>>(zod: Z) => {
	return Object.fromEntries(Object.entries(zod).map(([k, v]) => [k, zodToConvex(v)])) as {
		[k in keyof Z]: ConvexValidatorFromZod<Z[k]>;
	};
};
type ConvexUnionValidatorFromZod<T> = T extends z.core.$ZodType[]
	? VUnion<
		ConvexValidatorFromZod<T[number]>['type'],
		{
			[Index in keyof T]: T[Index] extends z.core.$ZodType
			? ConvexValidatorFromZod<T[Index]>
			: never;
		},
		'required',
		ConvexValidatorFromZod<T[number]>['fieldPaths']
	>
	: never;
type $InferZodRecordInput<Key extends string | number | symbol, Value> = undefined extends Key
	? string extends Key
	? Record<Key, Value>
	: number extends Key
	? Record<Key, Value>
	: symbol extends Key
	? Record<Key, Value>
	: Partial<Record<Key, Value>>
	: Record<Key, Value>;
type ConvexValidatorFromZod<Z extends z.core.$ZodType> =
	Z extends Zid<infer TableName>
	? VId<Id<TableName>>
	: Z extends ZodString
	? VString
	: Z extends ZodNumber
	? VFloat64
	: Z extends ZodNaN
	? VFloat64
	: Z extends ZodBigInt
	? VInt64
	: Z extends ZodBoolean
	? VBoolean
	: Z extends ZodNull
	? VNull
	: Z extends ZodUnknown
	? VAny
	: Z extends ZodAny
	? VAny
	: Z extends ZodArray<infer Inner>
	? VArray<
		ConvexValidatorFromZod<Inner>['type'][],
		ConvexValidatorFromZod<Inner>
	>
	: Z extends ZodObject<infer ZodShape>
	? VObject<
		{
			[Key in keyof ZodShape]: ConvexValidatorFromZod<ZodShape[Key]>;
		},
		{
			[key in keyof ZodShape]: ConvexValidatorFromZod<ZodShape[key]>;
		},
		'required',
		ConvexValidatorFromZod<ZodShape[keyof ZodShape]>['fieldPaths']
	>
	: Z extends ZodUnion<infer T>
	? ConvexUnionValidatorFromZod<T>
	: Z extends ZodDiscriminatedUnion<infer T>
	? VUnion<
		ConvexValidatorFromZod<T[number]>['type'],
		{
			-readonly [Index in keyof T]: ConvexValidatorFromZod<T[Index]>;
		},
		'required',
		ConvexValidatorFromZod<T[number]>['fieldPaths']
	>
	: Z extends ZodTuple<infer Inner>
	? VArray<
		ConvexValidatorFromZod<Inner[number]>['type'][],
		ConvexValidatorFromZod<Inner[number]>
	>
	: Z extends ZodLazy<infer Inner>
	? ConvexValidatorFromZod<Inner>
	: Z extends ZodLiteral<infer Literal>
	? VLiteral<Literal>
	: Z extends ZodEnum<z.core.util.EnumLike>
	? VUnion<
		Z['options'][number],
		{
			[Index in Exclude<
				keyof Z['options'],
				keyof any[]
			>]: VLiteral<Z['options'][Index]>;
		} & VLiteral<Z['options'][number]>[]
	>
	: Z extends ZodOptional<infer Inner>
	? ConvexValidatorFromZod<Inner> extends GenericValidator
	? VOptional<ConvexValidatorFromZod<Inner>>
	: never
	: Z extends ZodNullable<infer Inner>
	? ConvexValidatorFromZod<Inner> extends Validator<
		any,
		'required',
		any
	>
	? VUnion<
		null | ConvexValidatorFromZod<Inner>['type'],
		[ConvexValidatorFromZod<Inner>, VNull],
		'required',
		ConvexValidatorFromZod<Inner>['fieldPaths']
	>
	: ConvexValidatorFromZod<Inner> extends Validator<
		infer T,
		'optional',
		infer F
	>
	? VUnion<
		null | Exclude<
			ConvexValidatorFromZod<Inner>['type'],
			undefined
		>,
		[Validator<T, 'required', F>, VNull],
		'optional',
		ConvexValidatorFromZod<Inner>['fieldPaths']
	>
	: never
	: Z extends ZodDefault<infer Inner>
	? ConvexValidatorFromZod<Inner> extends GenericValidator
	? VOptional<ConvexValidatorFromZod<Inner>>
	: never
	: Z extends ZodRecord<infer K, infer V>
	? K extends infer ConstrainedK extends
	| ZodString
	| Zid
	| ZodUnion<
		[
			ZodString | Zid,
			ZodString | Zid,
			...(ZodString | Zid)[]
		]
	>
	? VRecord<
		$InferZodRecordInput<
			ConvexValidatorFromZod<ConstrainedK>['type'],
			ConvexValidatorFromZod<V>
		>,
		ConvexValidatorFromZod<ConstrainedK>,
		ConvexValidatorFromZod<V>
	>
	: never
	: Z extends ZodReadonly<infer Inner>
	? ConvexValidatorFromZod<Inner>
	: Z extends ZodPipe<infer Inner, any>
	? ConvexValidatorFromZod<Inner>
	: never;
