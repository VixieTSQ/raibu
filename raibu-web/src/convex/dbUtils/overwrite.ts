type OmitNever<T> = {
	[K in keyof T as T[K] extends never ? never : K]: T[K];
};
export type Overwrite<T, U> = Omit<T, keyof OmitNever<U>> & OmitNever<U>;
export const overwrite = <A extends Record<string, any>, B extends Record<string, any>>(
	a: A,
	b: B
): Overwrite<A, B> => ({ ...a, ...b });
