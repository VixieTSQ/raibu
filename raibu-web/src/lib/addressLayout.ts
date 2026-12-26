const fieldNames = {
	firstName: 'firstName',
	lastName: 'lastName',
	country: 'country',
	city: 'city',
	postalCode: 'zip',
	zone: 'province',
	address1: 'address1',
	address2: 'address2',
	phone: 'phone',
	company: 'company'
} as const;
export type FieldName = (typeof fieldNames)[keyof typeof fieldNames];
const fieldsMappings = {
	'{firstName}': fieldNames.firstName,
	'{lastName}': fieldNames.lastName,
	'{country}': fieldNames.country,
	'{city}': fieldNames.city,
	'{zip}': fieldNames.postalCode,
	'{province}': fieldNames.zone,
	'{address1}': fieldNames.address1,
	'{address2}': fieldNames.address2,
	'{phone}': fieldNames.phone,
	'{company}': fieldNames.company
} as const;
type TemplateField = keyof typeof fieldsMappings;

const defaultLayout =
	'{firstName}{lastName}_{company}_{address1}_{address2}_{city}_{country}{province}{zip}_{phone}';
const lineDelimiter = '_' as const;
const fieldRegexp = /({\w+})/g;

export type ZoneKey =
	| 'COUNTY'
	| 'EMIRATE'
	| 'GOVERNORATE'
	| 'PREFECTURE'
	| 'PROVINCE'
	| 'REGION'
	| 'STATE_AND_TERRITORY'
	| 'STATE';
export type Zone = {
	code: string;
	name: string;
};
export type Country = {
	name: string;
	code: string;
	continent: string;
	phoneNumberPrefix: number;
	autocompletionField: string;
	provinceKey: ZoneKey;
	labels: {
		address1: string;
		address2: string;
		city: string;
		company: string;
		country: string;
		firstName: string;
		lastName: string;
		phone: string;
		postalCode: string;
		zone: string;
	};
	optionalLabels: {
		address2: string;
	};
	formatting: {
		edit: string;
		show: string;
	};
	zones: Zone[];
};

export const buildOrderedFields = (country: Country): FieldName[][] => {
	const format = country ? country.formatting.edit : defaultLayout;

	return format.split(lineDelimiter).map((lineTemplate) => {
		const result = lineTemplate.match(fieldRegexp);
		if (!result) {
			return [];
		}

		return result.map((field) => fieldsMappings[field as TemplateField]);
	});
};
