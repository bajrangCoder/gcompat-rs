import 'dart:io'; import 'dart:isolate';
void main() async { final r = await Future.wait([1,2,3].map((n) => Isolate.run(() => List.generate(100000, (i) => i % n).length)));
 final a = await InternetAddress.lookup('registry.npmjs.org'); final p = await Process.run('/bin/busybox', ['echo','musl-child']);
 print('OK dart ${Platform.version.split(" ").first} isolates=${r.length} dns=${a.isNotEmpty} ${p.stdout.toString().trim()}'); }
