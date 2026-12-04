import 'package:analysis_server_plugin/plugin.dart';
import 'package:analysis_server_plugin/registry.dart';
import 'package:analyzer/analysis_rule/analysis_rule.dart';
import 'package:analyzer/analysis_rule/rule_context.dart';
import 'package:analyzer/analysis_rule/rule_visitor_registry.dart';
import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/error/error.dart';

import 'references.dart';

final plugin = IconWirePlugin();

class IconWirePlugin extends Plugin {
  @override
  String get name => 'IconWire Flutter';

  @override
  void register(PluginRegistry registry) {
    registry.registerLintRule(PreferMaterialSymbols());
  }
}

class PreferMaterialSymbols extends AnalysisRule {
  static const code = LintCode(
    'prefer_material_symbols',
    'Use a locally generated Material Symbol.',
    correctionMessage:
        'Preview this replacement with iconwire migrate --dry-run.',
  );

  PreferMaterialSymbols()
    : super(
        name: 'prefer_material_symbols',
        description: 'Detects references to Flutter’s built-in Material Icons.',
      );

  @override
  DiagnosticCode get diagnosticCode => code;

  @override
  void registerNodeProcessors(
    RuleVisitorRegistry registry,
    RuleContext context,
  ) {
    registry.addSimpleIdentifier(this, _IconVisitor(this));
  }
}

class _IconVisitor extends SimpleAstVisitor<void> {
  final PreferMaterialSymbols rule;
  _IconVisitor(this.rule);

  @override
  void visitSimpleIdentifier(SimpleIdentifier node) {
    final expression = iconExpression(node);
    if (expression != null && flutterIcon(node) != null) {
      rule.reportAtNode(expression);
    }
  }
}
