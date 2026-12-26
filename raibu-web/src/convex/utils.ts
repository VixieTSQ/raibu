import type { GenericDatabaseWriter, GenericDataModel, NamedTableInfo, Query } from 'convex/server';
import type { RandomReader } from '@oslojs/crypto/random';
import { encodeBase32LowerCaseNoPadding, encodeHexLowerCase } from '@oslojs/encoding';
import { sha256 } from '@oslojs/crypto/sha2';
import type { GenericValidator, Value as ConvexValue } from 'convex/values';
import type { RunQueryCtx, TableAggregate } from '@convex-dev/aggregate';
import type { DataModel } from './_generated/dataModel';

export const FRIENDLY_ERROR_MESSAGE =
	'Oops. Something went wrong on our side. Our amazing and very beautiful engineers have been notified. But in the meantime, go ahead and try again.';

export const minuteMilliseconds = 60 * 1000;
export const hourMilliseconds = minuteMilliseconds * 60;
export const dayMilliseconds = hourMilliseconds * 24;

export function assert(condition: unknown, message?: string): asserts condition {
	if (!condition) {
		throw new Error(message === undefined ? 'Failed assertion' : `Failed assertion: ${message}`);
	}
}

export const unreachable = (_: never): never => {
	throw new Error('Unreachable statement reached');
};

export const deleteAllIn = async <
	DataModel extends GenericDataModel,
	TableName extends keyof DataModel
>(
	ctx: { db: GenericDatabaseWriter<DataModel> },
	query: Query<NamedTableInfo<DataModel, TableName>>
) => {
	for await (const row of query) {
		await ctx.db.delete(row._id as any);
	}
};

export const getBoundsCheckedAggregatePage = async <
	TableName extends keyof DataModel,
	Namespace extends ConvexValue,
>(
	ctx: RunQueryCtx,
	aggregate: TableAggregate<{
		Namespace: Namespace;
		Key: number;
		DataModel: DataModel;
		TableName: TableName;
	}>,
	tableQuery: (key?: number) => Query<DataModel[TableName]>,
	namespace: Namespace,
	pageSize: number,
	page: number
) => {
	{
		const first = await tableQuery().first();
		if (first === null) return { count: 0, results: [] };
	}

	const offset = (page * -pageSize) + -1;

	const count = await aggregate.count(ctx, {
		namespace,
		bounds: {} as any
	});
	if (count < Math.abs(offset)) return { count, results: [] };

	const { key } = await aggregate.at(ctx, offset, { namespace });
	const results = await tableQuery(key).order('desc').take(pageSize);

	return { count, results };
};

export const randomReader: RandomReader = {
	read(bytes) {
		crypto.getRandomValues(bytes);
	}
};

export const generateToken = () => {
	const bytes = new Uint8Array(64);
	crypto.getRandomValues(bytes);
	const token = encodeBase32LowerCaseNoPadding(bytes);

	return token;
};
export const hashToken = (token: string) =>
	encodeHexLowerCase(sha256(new TextEncoder().encode(token)));

export function isValidator(v: Record<any, any>): v is GenericValidator {
	return !!v.isConvexValidator;
}

declare const _successfulFunctionResultSymbol: unique symbol;
export type Success<T> = { success: T } & typeof _successfulFunctionResultSymbol;
export const succeed = <T>(result: T) => ({ success: result }) as Success<typeof result>;

export type MaybePromise<T> = T | Promise<T>;
