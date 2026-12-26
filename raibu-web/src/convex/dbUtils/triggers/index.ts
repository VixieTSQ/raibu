import type {
	TableNamesInDataModel,
	WithoutSystemFields,
	WithOptionalSystemFields,
	FieldTypeFromFieldPath,
	GenericDataModel,
	GenericDocument,
	FieldPaths,
	NamedTableInfo,
	BetterOmit,
	GenericMutationCtx,
} from 'convex/server';
import type { DataModel, Doc, Id } from '../../_generated/dataModel';
import type { DatabaseReader, DatabaseWriter, MutationCtx, QueryCtx } from '../../_generated/server';
import type { MaybePromise } from '../../utils';
import QueryInitializerWithTriggers from './QueryInitializerWithTriggers';
import type { GenericId } from 'convex/values';
import type { Expand } from 'convex-helpers';
import type { TableAggregate } from '@convex-dev/aggregate';

export type QueryComparisonOperator = 'lte' | 'lt' | 'gte' | 'gt' | 'eq';
export type Trigger<
	Document extends GenericDocument,
	FieldNames extends string,
	DataModel extends GenericDataModel,
	TableName extends keyof DataModel & string = string
> =
	| {
		type: 'aggregate';
		aggregate: TableAggregate<{
			Key: any;
			DataModel: DataModel;
			TableName: TableName;
			Namespace: any;
		}> |
		TableAggregate<{
			Key: any;
			DataModel: DataModel;
			TableName: TableName;
		}>
	}
	| {
		type: 'delete';
		callback: (event: {
			ctx: Expand<BetterOmit<GenericMutationCtx<DataModel>, 'auth'>>;
			id: GenericId<TableName>;
		}) => MaybePromise<void>;
	}
	| (FieldNames extends unknown
		? {
			type: 'transformField';
			field: FieldNames;
			callback: (value: FieldTypeFromFieldPath<Document, FieldNames>) => FieldTypeFromFieldPath<Document, FieldNames>;
		}
		: never);

type TriggerWithDataModel<TableName extends TableNamesInDataModel<DataModel>> = Trigger<
	NamedTableInfo<DataModel, TableName>['document'],
	FieldPaths<NamedTableInfo<DataModel, TableName>>,
	DataModel,
	TableName
>;
export type Triggers = {
	[TableName in TableNamesInDataModel<DataModel>]?: TriggerWithDataModel<TableName>[];
};

export class DatabaseReaderWithTriggers<
	Ctx extends Expand<BetterOmit<QueryCtx, 'auth'>> = Expand<BetterOmit<QueryCtx, 'auth'>>
> implements DatabaseReader {
	public constructor(
		protected ctx: Ctx,
		protected triggers: Triggers
	) { }

	public get<TableName extends TableNamesInDataModel<DataModel>>(id: Id<TableName>) {
		return this.ctx.db.get(id);
	}

	public query<TableName extends TableNamesInDataModel<DataModel>>(tableName: TableName) {
		return new QueryInitializerWithTriggers(this.ctx.db.query(tableName), this.triggers[tableName]);
	}

	public normalizeId<TableName extends TableNamesInDataModel<DataModel>>(
		tableName: TableName,
		id: string
	) {
		return this.ctx.db.normalizeId(tableName, id);
	}

	public get system() {
		return this.ctx.db.system;
	}

	protected asCtx = () => ({
		...this.ctx,
		db: this
	});
}

export class DatabaseWriterWithTriggers
	extends DatabaseReaderWithTriggers<Expand<BetterOmit<MutationCtx, 'auth'>>>
	implements DatabaseWriter {
	public constructor(ctx: Expand<BetterOmit<MutationCtx, 'auth'>>, triggers: Triggers) {
		super(ctx, triggers);
	}

	private getAggregateTriggers = <TableName extends TableNamesInDataModel<DataModel>>(
		triggers: NonNullable<typeof this.triggers[TableName]>
	) => {
		return triggers.filter((trigger) => trigger.type === 'aggregate') as Extract<typeof triggers[number], { type: "aggregate" }>[];
	}

	private transformField = async (value: any, fieldPath: string[], callback: any) => {
		if (fieldPath.length === 1) {
			if (value[fieldPath[0]] === undefined) return;

			value[fieldPath[0]] = await callback(value[fieldPath[0]]);
		} else {
			const field = fieldPath.shift();

			if (value[field!] === undefined) return;

			await this.transformField(value[field!], fieldPath, callback);
		}
	}

	public async insert<TableName extends TableNamesInDataModel<DataModel>>(
		table: TableName,
		value: WithoutSystemFields<Doc<TableName>>
	) {
		const triggers = this.triggers[table];
		if (triggers === undefined) {
			return await this.ctx.db.insert(table, value);
		}

		const finalValue = await triggers.reduce<Promise<WithoutSystemFields<Doc<TableName>>>>(
			async (value, trigger): Promise<WithoutSystemFields<Doc<TableName>>> => {
				if (trigger.type === 'transformField') {
					const newValue = await value;

					this.transformField(newValue, trigger.field.split('.'), trigger.callback)

					return newValue;
				}

				return value;
			},
			Promise.resolve(value)
		);

		const id = await this.ctx.db.insert(table, finalValue);

		for (const trigger of this.getAggregateTriggers(triggers)) {
			await trigger.aggregate.insert(this.ctx, (await this.ctx.db.get(id))!)
		}

		return id;
	}

	public async patch<TableName extends TableNamesInDataModel<DataModel>>(
		id: Id<TableName>,
		value: Partial<Doc<TableName>>
	) {
		const triggers = this.getTriggersFromId(id);
		if (triggers === undefined) {
			return await this.ctx.db.patch(id, value);
		}

		const finalValue = await triggers.reduce<Promise<Partial<Doc<TableName>>>>(
			async (value, trigger): Promise<Partial<Doc<TableName>>> => {
				if (trigger.type === 'transformField') {
					const newValue = await value;

					this.transformField(newValue, trigger.field.split('.'), trigger.callback)

					return newValue;
				}

				return value;
			},
			Promise.resolve(value)
		);

		const aggregateTriggers = this.getAggregateTriggers<TableName>(triggers as any);
		if (aggregateTriggers.length === 0) {
			await this.ctx.db.patch(id, finalValue);
		} else {
			const oldDoc = await this.ctx.db.get(id);

			await this.ctx.db.patch(id, finalValue);

			if (oldDoc !== null) {
				for (const trigger of aggregateTriggers) {
					const newDoc = await this.ctx.db.get(id);

					await trigger.aggregate.replace(this.ctx, oldDoc, newDoc!)
				}
			}
		}
	}

	public async replace<TableName extends TableNamesInDataModel<DataModel>>(
		id: Id<TableName>,
		value: WithOptionalSystemFields<Doc<TableName>>
	) {
		const triggers = this.getTriggersFromId(id);
		if (triggers === undefined) {
			return await this.ctx.db.replace(id, value);
		}

		const finalValue = await triggers.reduce<Promise<WithOptionalSystemFields<Doc<TableName>>>>(
			async (value, trigger): Promise<WithOptionalSystemFields<Doc<TableName>>> => {
				if (trigger.type === 'transformField') {
					const newValue = await value;

					this.transformField(newValue, trigger.field.split('.'), trigger.callback)

					return newValue;
				}

				return value;
			},
			Promise.resolve(value)
		);

		const aggregateTriggers = this.getAggregateTriggers<TableName>(triggers as any);
		if (aggregateTriggers.length === 0) {
			await this.ctx.db.replace(id, finalValue);
		} else {
			const oldDoc = await this.ctx.db.get(id);

			await this.ctx.db.replace(id, finalValue);

			if (oldDoc !== null) {
				for (const trigger of aggregateTriggers) {
					const newDoc = await this.ctx.db.get(id);

					await trigger.aggregate.replace(this.ctx, oldDoc, newDoc!)
				}
			}
		}
	}

	public async delete<TableName extends TableNamesInDataModel<DataModel>>(id: Id<TableName>) {
		const triggers = this.getTriggersFromId(id);
		if (triggers !== undefined) {
			for (const trigger of triggers) {
				if (trigger.type === 'delete')
					await trigger.callback({
						ctx: this.asCtx(),
						id
					});
			}
		}

		if (triggers !== undefined) {
			const aggregateTriggers = this.getAggregateTriggers<TableName>(triggers as any);

			if (aggregateTriggers.length !== 0) {
				const oldDoc = await this.ctx.db.get(id);

				await this.ctx.db.delete(id);

				if (oldDoc !== null) {
					for (const trigger of aggregateTriggers) {
						await trigger.aggregate.delete(this.ctx, oldDoc)
					}
				}

				return;
			}
		}

		await this.ctx.db.delete(id);
	}

	private getTriggersFromId<TableName extends TableNamesInDataModel<DataModel>>(
		id: Id<TableName>
	): TriggerWithDataModel<TableName>[] | undefined {
		for (const tableName of Object.keys(this.triggers) as (keyof typeof this.triggers)[]) {
			if (this.ctx.db.normalizeId(tableName, id) !== null) {
				return this.triggers[tableName as TableName];
			}
		}
	}
}

export class TableTriggers<Table extends keyof DataModel> {
	public readonly triggers: Trigger<
		NamedTableInfo<DataModel, Table>['document'],
		FieldPaths<NamedTableInfo<DataModel, Table>>,
		DataModel,
		Table
	>[] = [];

	public constructor(
		public readonly table: Table
	) { }

	public addTransformTrigger = <FieldPath extends FieldPaths<NamedTableInfo<DataModel, Table>>>(
		path: FieldPath,
		trigger: (value: FieldTypeFromFieldPath<NamedTableInfo<DataModel, Table>['document'], FieldPath>) =>
			FieldTypeFromFieldPath<NamedTableInfo<DataModel, Table>['document'], FieldPath>
	) => {
		this.triggers.push({ type: 'transformField', field: path, callback: trigger } as any); // TODO: ??

		return this;
	};

	public addDeleteTrigger = (
		trigger: Extract<
			typeof this.triggers[number],
			{ type: 'delete' }
		>['callback']
	) => {
		this.triggers.push({ type: 'delete', callback: trigger });

		return this;
	};

	public addAggregateTrigger = (
		aggregate: Extract<
			typeof this.triggers[number],
			{ type: 'aggregate' }
		>['aggregate']
	) => {
		this.triggers.push({ type: 'aggregate', aggregate });

		return this;
	};
}