import type { Linter } from "eslint";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";

const config: Linter.Config[] = defineConfig(
	{ ignores: ["**/node_modules/**"] },
	...tseslint.configs.strictTypeChecked,
	...tseslint.configs.stylisticTypeChecked,
	{
		languageOptions: {
			parserOptions: {
				projectService: true,
				tsconfigRootDir: import.meta.dirname,
			},
		},
		rules: {
			"@typescript-eslint/typedef": [
				"error",
				{
					arrayDestructuring: true,
					arrowParameter: true,
					memberVariableDeclaration: true,
					objectDestructuring: true,
					parameter: true,
					propertyDeclaration: true,
					variableDeclaration: true,
					variableDeclarationIgnoreFunction: false,
				},
			],
			"@typescript-eslint/explicit-function-return-type": "error",
			"@typescript-eslint/explicit-module-boundary-types": "error",
			"@typescript-eslint/explicit-member-accessibility": [
				"error",
				{ accessibility: "explicit" },
			],
			// Contradicts the mandatory annotations.
			"@typescript-eslint/no-inferrable-types": "off",
			// Configuration comes from the TOML file passed with --config, never from the environment.
			"no-restricted-properties": [
				"error",
				{
					object: "process",
					property: "env",
					message: "No environment variables: read the TOML configuration.",
				},
				{
					object: "Bun",
					property: "env",
					message: "No environment variables: read the TOML configuration.",
				},
			],
			"no-restricted-syntax": [
				"error",
				{
					selector:
						"MemberExpression[object.type='MetaProperty'][object.meta.name='import'][object.property.name='meta'][property.name='env']",
					message: "No environment variables: read the TOML configuration.",
				},
			],
		},
	},
);

export default config;
