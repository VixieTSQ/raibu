import type {
	QueryInitializer,
	IndexRangeBuilder,
	OrderedQuery,
	Query,
	IndexNames,
	NamedIndex,
	IndexRange,
	SearchIndexNames,
	SearchFilter,
	SearchFilterBuilder,
	NamedSearchIndex,
	PaginationOptions,
	FilterBuilder,
	Expression,
	GenericDocument,
	GenericIndexFields,
	FieldTypeFromFieldPath
} from 'convex/server';
import type { DataModel, Doc, TableNames } from '../../_generated/dataModel';
import { assert } from '../../utils';
import type { QueryComparisonOperator, Trigger, Triggers } from '.';

type QueryComparisonTrigger<
	Document extends GenericDocument,
	FieldName extends string = string
> = Extract<Trigger<Document, FieldName, DataModel>, { type: 'transformField' }>;

class UpperBoundIndexRangeBuilderWithTriggers<
	B extends Omit<IndexRangeBuilder<Document, IndexFields, FieldNum>, 'eq' | 'gt' | 'gte'>,
	Document extends GenericDocument,
	IndexFields extends GenericIndexFields,
	FieldNum extends number = 0
> implements Omit<IndexRangeBuilder<Document, IndexFields, FieldNum>, 'eq' | 'gt' | 'gte'> {
	protected constructor(
		protected b: B,
		protected triggers: QueryComparisonTrigger<Document, IndexFields[FieldNum]>[]
	) { }

	public lt = (
		fieldName: IndexFields[FieldNum],
		value: FieldTypeFromFieldPath<Document, IndexFields[FieldNum]>
	) => this.b.lt(fieldName, this.runThroughTriggers(value, fieldName, 'lt'));

	public lte = (
		fieldName: IndexFields[FieldNum],
		value: FieldTypeFromFieldPath<Document, IndexFields[FieldNum]>
	) => this.b.lte(fieldName, this.runThroughTriggers(value, fieldName, 'lte'));

	protected runThroughTriggers = (
		value: FieldTypeFromFieldPath<Document, IndexFields[FieldNum]>,
		fieldName: IndexFields[FieldNum],
		operator: QueryComparisonOperator
	) =>
		this.triggers.reduce<FieldTypeFromFieldPath<Document, IndexFields[FieldNum]>>(
			(value, trigger) =>
				trigger.field === fieldName
					? trigger.callback(value)
					: value,
			value
		);

	private export = () => (this.b as any).export();
}

class LowerBoundIndexRangeBuilderWithTriggers<
	B extends Omit<IndexRangeBuilder<Document, any>, 'eq'>,
	Document extends GenericDocument,
	IndexFields extends GenericIndexFields,
	FieldNum extends number = 0
>
	extends UpperBoundIndexRangeBuilderWithTriggers<B, Document, IndexFields, FieldNum>
	implements Omit<IndexRangeBuilder<Document, any>, 'eq'> {
	protected constructor(b: B, triggers: QueryComparisonTrigger<Document, IndexFields[FieldNum]>[]) {
		super(b, triggers);
	}

	public gt = (
		fieldName: IndexFields[FieldNum],
		value: FieldTypeFromFieldPath<Document, IndexFields[FieldNum]>
	) => this.b.gt(fieldName, this.runThroughTriggers(value, fieldName, 'gt'));

	public gte = (
		fieldName: IndexFields[FieldNum],
		value: FieldTypeFromFieldPath<Document, IndexFields[FieldNum]>
	) => this.b.gte(fieldName, this.runThroughTriggers(value, fieldName, 'gte'));
}

class IndexRangeBuilderWithTriggers<
	Document extends GenericDocument,
	IndexFields extends GenericIndexFields,
	FieldNum extends number = 0
>
	extends LowerBoundIndexRangeBuilderWithTriggers<
		IndexRangeBuilder<Document, IndexFields, FieldNum>,
		Document,
		IndexFields,
		FieldNum
	>
	implements Omit<IndexRangeBuilder<Document, IndexFields, FieldNum>, '_isIndexRange'> {
	public constructor(
		b: IndexRangeBuilder<Document, IndexFields, FieldNum>,
		triggers: Trigger<Document, IndexFields[FieldNum], DataModel>[]
	) {
		super(
			b,
			triggers.filter((triggers) => triggers.type === 'transformField')
		);
	}

	public eq = (
		fieldName: IndexFields[FieldNum],
		value: FieldTypeFromFieldPath<Document, IndexFields[FieldNum]>
	) => {
		const newB = this.b.eq(fieldName, this.runThroughTriggers(value, fieldName, 'eq'));

		return new IndexRangeBuilderWithTriggers(newB as any, this.triggers) as unknown as typeof newB;
	};
}

class OrderedQueryWithTriggers<T extends TableNames, Q extends OrderedQuery<DataModel[T]>>
	implements OrderedQuery<DataModel[T]> {
	private iterator?: AsyncIterator<Doc<T>>;

	public constructor(protected q: Q) { }

	[Symbol.asyncIterator](): AsyncIterator<Doc<T>, any, undefined> {
		this.iterator = this.q[Symbol.asyncIterator]();

		return this;
	}
	public next = () => {
		assert(this.iterator !== undefined);

		return this.iterator.next();
	};
	public return = () => {
		assert(this.iterator !== undefined && this.iterator.return !== undefined);

		return this.iterator.return();
	};

	// TODO: Filter
	public filter = (predicate: (q: FilterBuilder<DataModel[T]>) => Expression<boolean>) => {
		this.q = this.q.filter(predicate);

		return this;
	};

	public paginate = (paginationOpts: PaginationOptions) => this.q.paginate(paginationOpts);
	public collect = () => this.q.collect();
	public take = (n: number) => this.q.take(n);
	public first = () => this.q.first();
	public unique = () => this.q.unique();
}

class QueryWithTriggers<T extends TableNames, Q extends Query<DataModel[T]>>
	extends OrderedQueryWithTriggers<T, Q>
	implements Query<DataModel[T]> {
	public constructor(q: Q) {
		super(q);
	}

	public order = (order: 'asc' | 'desc') =>
		new OrderedQueryWithTriggers(this.q.order(order)) as OrderedQuery<DataModel[T]>;
}

export default class QueryInitializerWithTriggers<T extends TableNames>
	extends QueryWithTriggers<T, QueryInitializer<DataModel[T]>>
	implements QueryInitializer<DataModel[T]> {
	constructor(
		q: QueryInitializer<DataModel[T]>,
		protected triggers: Triggers[T]
	) {
		super(q);
	}

	public fullTableScan = () => new QueryWithTriggers(this.q.fullTableScan()) as Query<DataModel[T]>;

	public withIndex = <IndexName extends IndexNames<DataModel[T]>>(
		indexName: IndexName,
		indexRange?: (q: IndexRangeBuilder<Doc<T>, NamedIndex<DataModel[T], IndexName>>) => IndexRange
	) => {
		return new QueryWithTriggers(
			this.q.withIndex(
				indexName,
				indexRange === undefined
					? undefined
					: (q) =>
						indexRange(
							new IndexRangeBuilderWithTriggers(
								q,
								(this.triggers ?? []) as any
							) as unknown as IndexRangeBuilder<Doc<T>, NamedIndex<DataModel[T], IndexName>>
						)
			)
		) as Query<DataModel[T]>;
	};

	// TODO: Search query
	public withSearchIndex = <IndexName extends SearchIndexNames<DataModel[T]>>(
		indexName: IndexName,
		searchFilter: (
			q: SearchFilterBuilder<Doc<T>, NamedSearchIndex<DataModel[T], IndexName>>
		) => SearchFilter
	) => {
		return new OrderedQueryWithTriggers(
			this.q.withSearchIndex(indexName, searchFilter)
		) as OrderedQuery<DataModel[T]>;
	};

	/* @internal */
	public count = (): Promise<number> => (this.q as any).count();
}
