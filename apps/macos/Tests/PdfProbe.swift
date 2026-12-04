// Copyright © 2026 Rohit Kumar Pulamarasetty. SPDX-License-Identifier: Apache-2.0
// Independent development-only PDFKit acceptance probe; never bundled with the app.
import AppKit
import PDFKit
import Foundation
let args=CommandLine.arguments
 guard args.count==3,let document=PDFDocument(url:URL(fileURLWithPath:args[1])),!document.isLocked else {fatalError("Expected a readable test PDF and private output directory")}
var pages:[[String:Any]]=[]
for index in 0..<document.pageCount {
    guard let page=document.page(at:index) else {fatalError("Missing page")}
    let bounds=page.bounds(for:.mediaBox)
    let scale=min(400/bounds.width,400/bounds.height)
    let width=Int(ceil(bounds.width*scale)),height=Int(ceil(bounds.height*scale))
    guard let space=CGColorSpace(name:CGColorSpace.sRGB),let context=CGContext(data:nil,width:width,height:height,bitsPerComponent:8,bytesPerRow:0,space:space,bitmapInfo:CGImageAlphaInfo.premultipliedLast.rawValue) else {fatalError("Page context failed")}
    context.setFillColor(CGColor(colorSpace:space,components:[1,1,1,1])!);context.fill(CGRect(x:0,y:0,width:width,height:height))
    context.scaleBy(x:scale,y:scale);page.draw(with:.mediaBox,to:context)
    guard let cg=context.makeImage(),let bytes=NSBitmapImageRep(cgImage:cg).representation(using:.png,properties:[:]) else {fatalError("Page rendering failed")}
    let name="page-\(index+1).png"
    try bytes.write(to:URL(fileURLWithPath:args[2]).appendingPathComponent(name),options:.withoutOverwriting)
    pages.append(["width":bounds.width,"height":bounds.height,"text":page.string ?? "","png":name])
}
let metadata=document.documentAttributes ?? [:]
let result:[String:Any]=["pages":pages,"title":metadata[PDFDocumentAttribute.titleAttribute] as? String ?? "","author":metadata[PDFDocumentAttribute.authorAttribute] as? String ?? ""]
let json=try JSONSerialization.data(withJSONObject:result,options:[.sortedKeys])
FileHandle.standardOutput.write(json)
