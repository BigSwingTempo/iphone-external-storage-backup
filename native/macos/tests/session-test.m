// Run from the repository root (does not access a real iPhone):
// xcrun clang -fobjc-arc -framework Foundation -framework AppKit -framework ImageCaptureCore native/macos/tests/session-test.m -o /tmp/iphone-session-test && /tmp/iphone-session-test
#define main source_program_main
#import "../iphone-source.m"
#undef main
#include <assert.h>
@interface FakeCamera : NSObject
@property(nonatomic) BOOL hasOpenSession;
@property(nonatomic, getter=isAccessRestrictedAppleDevice) BOOL accessRestrictedAppleDevice;
@property(nonatomic) NSUInteger requests;
- (void)requestOpenSession;
- (NSString *)name;
- (NSArray *)mediaFiles;
@end
@implementation FakeCamera
- (void)requestOpenSession { self.requests++; }
- (NSString *)name {return @"Test iPhone";}
- (NSArray *)mediaFiles {return @[];}
@end
@interface TestSource : Source
@property(nonatomic) NSUInteger failures;
@end
@implementation TestSource
- (void)fatal:(NSString *)message { self.failures++; }
@end
@interface FakeFile : NSObject
@property(nonatomic,strong) NSDate *creationDate;
@end
@implementation FakeFile
@end
@interface OrderingSource : TestSource
@end
@implementation OrderingSource
- (void)next {} // Inspect selection without downloading anything.
@end
int main(void) {
 @autoreleasepool {
    FakeCamera *camera=[FakeCamera new];
    TestSource *source=[TestSource new];source.camera=(ICCameraDevice *)camera;
    [source openSession];[source openSession];assert(camera.requests==1);
    NSError *locked=[NSError errorWithDomain:ICErrorDomain code:ICReturnDeviceIsPasscodeLocked userInfo:nil];
    [source device:(ICDevice *)camera didOpenSessionWithError:locked];
    assert(source.failures==0&&source.sessionRetry!=nil);
    [source.sessionRetry fire];assert(camera.requests==2&&source.openingSession);
    [source cameraDeviceDidRemoveAccessRestriction:(ICCameraDevice *)camera];assert(camera.requests==2);
    camera.hasOpenSession=YES;
    [source device:(ICDevice *)camera didOpenSessionWithError:nil];
    assert(source.sessionRetry==nil&&!source.openingSession);
    [source openSession];assert(camera.requests==2);
    camera=[FakeCamera new];source=[TestSource new];source.camera=(ICCameraDevice *)camera;
    [source openSession];camera.hasOpenSession=YES;
    [source device:(ICDevice *)camera didOpenSessionWithError:locked];
    [source.sessionRetry fire];
    [source cameraDeviceDidRemoveAccessRestriction:(ICCameraDevice *)camera];
    assert(source.failures==0&&camera.requests==1);
    [source.sessionRetry invalidate];
    camera=[FakeCamera new];source=[TestSource new];source.camera=(ICCameraDevice *)camera;
    [source openSession];
    [source device:(ICDevice *)camera didOpenSessionWithError:[NSError errorWithDomain:ICErrorDomain code:ICReturnDeviceIsBusyEnumerating userInfo:nil]];
    assert(source.failures==0&&source.sessionRetry!=nil);
    [source cameraDeviceDidRemoveAccessRestriction:(ICCameraDevice *)camera];
    assert(camera.requests==2&&source.sessionRetry==nil);
    camera=[FakeCamera new];source=[TestSource new];source.camera=(ICCameraDevice *)camera;
    for(int n=0;n<6;n++) {
      if(n==0)[source openSession];else [source.sessionRetry fire];
      [source device:(ICDevice *)camera didOpenSessionWithError:locked];
    }
    assert(camera.requests==6&&source.failures==1);
    camera=[FakeCamera new];source=[TestSource new];source.camera=(ICCameraDevice *)camera;
    [source openSession];
    [source device:(ICDevice *)camera didOpenSessionWithError:[NSError errorWithDomain:NSCocoaErrorDomain code:ICReturnDeviceIsPasscodeLocked userInfo:nil]];
    assert(source.failures==1&&source.sessionRetry==nil);
    camera=[FakeCamera new];camera.hasOpenSession=YES;
    source=[TestSource new];source.camera=(ICCameraDevice *)camera;source.persistent=YES;
    [source arm:180 message:@"test timeout"];
    [source deviceDidBecomeReadyWithCompleteContentCatalog:(ICCameraDevice *)camera];
    assert(source.ready&&!source.watchdog.valid&&source.failures==0);
    NSDictionary *command=@{@"command":@"backup",@"device":@"Test iPhone",@"folder":@"/tmp/test",@"limit":@10};
    [source handleCommand:command];
    assert(!source.backup&&source.ready&&camera.requests==0&&source.failures==0);
    [source handleCommand:command];
    assert(!source.backup&&camera.requests==0&&source.failures==0);
    camera.accessRestrictedAppleDevice=YES;[source handleCommand:command];assert(source.failures==1);
    camera.accessRestrictedAppleDevice=NO;
    [source invalidateCatalog];assert(source.failures==2);
    source.backup=YES;[source invalidateCatalog];assert(source.catalogDirty&&source.failures==2);
    camera=[FakeCamera new];camera.hasOpenSession=YES;
    OrderingSource *ordered=[OrderingSource new];ordered.camera=(ICCameraDevice *)camera;ordered.ready=YES;ordered.persistent=YES;
    FakeFile *missing=[FakeFile new],*early=[FakeFile new],*late=[FakeFile new],*tie=[FakeFile new];
    early.creationDate=[NSDate dateWithTimeIntervalSince1970:100];late.creationDate=[NSDate dateWithTimeIntervalSince1970:200];tie.creationDate=late.creationDate;
    ordered.catalog=(NSArray *)@[missing,late,early,tie];
    NSMutableDictionary *sorted=[command mutableCopy];sorted[@"order"]=@"newest";
    [ordered handleCommand:sorted];assert(([ordered.files isEqualToArray:@[late,tie,early,missing]]));
    [ordered handleCommand:@{@"command":@"stop"}];assert(ordered.stopRequested);
    ordered.backup=NO;sorted[@"order"]=@"oldest";
    [ordered handleCommand:sorted];assert((!ordered.stopRequested&&[ordered.files isEqualToArray:@[early,late,tie,missing]]));
    ordered.backup=NO;sorted[@"order"]=@"catalog";
    [ordered handleCommand:sorted];assert([ordered.files isEqualToArray:ordered.catalog]);
    ordered.backup=NO;sorted[@"ids"]=@[@2,@0];
    [ordered handleCommand:sorted];assert(([ordered.files isEqualToArray:@[early,missing]]));
    ordered.backup=NO;sorted[@"ids"]=@[];[ordered handleCommand:sorted];assert(ordered.limit==0&&ordered.files.count==0);
    ordered.backup=NO;sorted[@"ids"]=@[@9];[ordered handleCommand:sorted];assert(ordered.failures==1);
    ordered.backup=NO;sorted[@"ids"]=@[@1,@1];[ordered handleCommand:sorted];assert(ordered.failures==2);
    source=[TestSource new];source.persistent=YES;source.backup=YES;source.stopRequested=YES;source.limit=10;source.index=1;
    [source next];assert(!source.backup); // Stops before requesting another file.
    puts("PASS: date ordering, stable ties, missing dates, catalog order and stop protocol;  duplicate requests prevented, lock retry, restored-access guard, success cleanup, retry cap, unrelated errors fail immediately");
 }
 return 0;
}
