/**
 * ts-morph's `Node.isX()` guards as eess-ts reads them without ts-morph (bug 0725): a node, the native
 * view's or the caller's own ts-morph node, is of a kind when its `getKindName()` names that kind.
 * ts-morph's guards compare `getKind()` with its own `SyntaxKind`, so a node another TypeScript
 * numbered (the caller's ts-morph, the project's `typescript`) answers them by number; its kind's name
 * is the same in every TypeScript, and is what this reads.
 */
import type {
  ArrowFunction,
  CallExpression,
  ClassDeclaration,
  ConstructorDeclaration,
  FunctionDeclaration,
  FunctionExpression,
  GetAccessorDeclaration,
  InterfaceDeclaration,
  IntersectionTypeNode,
  JsxElement,
  JsxSelfClosingElement,
  MethodDeclaration,
  Node,
  ParenthesizedTypeNode,
  PropertyDeclaration,
  PropertySignature,
  SetAccessorDeclaration,
  TypeAliasDeclaration,
  TypeReferenceNode,
} from 'ts-morph'
import { callMethod, member } from './native-read.js'

/** ts-morph's `Node.isNode()`, as ts-morph itself reads it: a value with a `compilerNode`. */
export function isNode(v: unknown): v is Node {
  return v !== undefined && v !== null && member(v, 'compilerNode') != null
}

/** Whether `v` is a node whose `getKindName()` is `name`. */
function named(v: unknown, name: string): boolean {
  return typeof member(v, 'getKindName') === 'function' && callMethod(v, 'getKindName') === name
}

export const isArrowFunction = (v: unknown): v is ArrowFunction => named(v, 'ArrowFunction')
export const isCallExpression = (v: unknown): v is CallExpression => named(v, 'CallExpression')
export const isClassDeclaration = (v: unknown): v is ClassDeclaration =>
  named(v, 'ClassDeclaration')
export const isConstructorDeclaration = (v: unknown): v is ConstructorDeclaration =>
  named(v, 'Constructor')
export const isFunctionDeclaration = (v: unknown): v is FunctionDeclaration =>
  named(v, 'FunctionDeclaration')
export const isFunctionExpression = (v: unknown): v is FunctionExpression =>
  named(v, 'FunctionExpression')
export const isGetAccessorDeclaration = (v: unknown): v is GetAccessorDeclaration =>
  named(v, 'GetAccessor')
export const isInterfaceDeclaration = (v: unknown): v is InterfaceDeclaration =>
  named(v, 'InterfaceDeclaration')
export const isIntersectionTypeNode = (v: unknown): v is IntersectionTypeNode =>
  named(v, 'IntersectionType')
export const isJsxElement = (v: unknown): v is JsxElement => named(v, 'JsxElement')
export const isJsxSelfClosingElement = (v: unknown): v is JsxSelfClosingElement =>
  named(v, 'JsxSelfClosingElement')
export const isMethodDeclaration = (v: unknown): v is MethodDeclaration =>
  named(v, 'MethodDeclaration')
export const isParenthesizedTypeNode = (v: unknown): v is ParenthesizedTypeNode =>
  named(v, 'ParenthesizedType')
export const isPropertyDeclaration = (v: unknown): v is PropertyDeclaration =>
  named(v, 'PropertyDeclaration')
export const isPropertySignature = (v: unknown): v is PropertySignature =>
  named(v, 'PropertySignature')
export const isSetAccessorDeclaration = (v: unknown): v is SetAccessorDeclaration =>
  named(v, 'SetAccessor')
export const isTypeAliasDeclaration = (v: unknown): v is TypeAliasDeclaration =>
  named(v, 'TypeAliasDeclaration')
export const isTypeReference = (v: unknown): v is TypeReferenceNode => named(v, 'TypeReference')
