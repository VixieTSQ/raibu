import { mapValues } from 'lodash-es';
import { assert } from './utils';

export type VariantDefinition = Record<string, Record<string, any>>;
type VariantConstructor<Variants extends VariantDefinition> = {
	[Variant in keyof Variants]: { name: Variant; state: Variants[Variant] };
}[keyof Variants];

export type MachineDefinition<Variants extends VariantDefinition> = {
	readonly [Variant in keyof Variants]: Record<
		string,
		(this: Variants[Variant], ...args: any) => VariantConstructor<Variants>
	>;
};

export class Machine<
	const Definition extends MachineDefinition<Variants>,
	const Variants extends VariantDefinition
> {
	private definition: {
		[Variant in keyof Definition]: {
			[Action in keyof Definition[Variant]]: (
				...args: Parameters<Definition[Variant][Action]>
			) => void;
		};
	};
	public current: {
		[Variant in keyof Variants]: {
			name: Variant;
			state: Variants[Variant];
		} & (typeof this.definition)[Variant];
	}[keyof Variants] = $state()!;

	public constructor(initial: VariantConstructor<Variants>, definition: Definition) {
		this.definition = mapValues(definition, (actions, variant) => {
			return mapValues(actions, (action) => {
				return (...args: Parameters<typeof action>) => {
					assert(this.current.name === variant);

					const result = (action as ((this: Variants[keyof Variants], ...args: any) => VariantConstructor<Variants>)).apply(this.current.state, args);

					const resultState = $state({
						...result,
						...this.definition[result.name]
					});
					this.current = resultState;
				};
			});
		}) as typeof this.definition;

		const initialState = $state({
			...initial,
			...this.definition[initial.name]
		});
		this.current = initialState;
	}
}
